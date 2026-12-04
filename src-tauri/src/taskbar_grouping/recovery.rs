//! Keeps a copy of the original window identities in a process that outlives the writer.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use super::native::{self, WindowIdentity};

pub(super) const WORKER_ARGUMENT: &str = "--taskbar-recovery-worker";
const READY_TIMEOUT: Duration = Duration::from_secs(10);
const GROUP_PREFIX: &str = "WitsTools.Taskbar.Project.";

pub(super) fn activation_app_id(activation: Uuid) -> Vec<u16> {
    format!("{GROUP_PREFIX}{}", activation.simple())
        .encode_utf16()
        .collect()
}

pub(super) fn is_group_app_id(app_id: &[u16]) -> bool {
    app_id.starts_with(&GROUP_PREFIX.encode_utf16().collect::<Vec<_>>())
}

// Clear only exact WITS activation IDs whose record is absent. Recheck the
// window, its current property, and the journal immediately before writing.
pub(super) fn reset_missing_identity(
    window: WindowIdentity,
    directory: &Path,
    active: &HashSet<Vec<u16>>,
) -> Result<()> {
    let Ok(Some(current)) = window.read_app_id() else {
        return Ok(());
    };
    let Ok(decoded) = String::from_utf16(&current) else {
        return Ok(());
    };
    let Some(activation) = decoded
        .strip_prefix(GROUP_PREFIX)
        .and_then(|suffix| Uuid::parse_str(suffix).ok())
    else {
        return Ok(());
    };
    let journal = directory.join(format!("{activation}.json"));
    if current != activation_app_id(activation)
        || active.contains(&current)
        || journal.try_exists()?
    {
        return Ok(());
    }
    if window.is_current()?
        && window.read_app_id()?.as_deref() == Some(current.as_slice())
        && !journal.try_exists()?
    {
        window.write_app_id(None)?;
        if window.is_current()? {
            ensure!(
                window.read_app_id()?.is_none(),
                "Windows did not clear a stale WITS taskbar identity."
            );
        }
    }
    Ok(())
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Member {
    pub(super) window: WindowIdentity,
    pub(super) original: Option<Vec<u16>>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct RecoveryPlan {
    pub(super) group_app_id: Vec<u16>,
    pub(super) members: Vec<Member>,
}

impl RecoveryPlan {
    // A reused handle or a property changed by another owner needs no write.
    // Continue through the remaining windows even if one restore fails.
    pub(super) fn restore(&self) -> Result<()> {
        self.restore_members(&self.members)
    }

    pub(super) fn restore_members(&self, members: &[Member]) -> Result<()> {
        let mut first_error = None;
        for member in members {
            if let Err(error) = self.restore_member(member) {
                first_error.get_or_insert(error);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    fn restore_member(&self, member: &Member) -> Result<()> {
        let window = member.window;
        if !window.is_current()?
            || window.read_app_id()?.as_deref() != Some(self.group_app_id.as_slice())
        {
            return Ok(());
        }
        if window.is_current()? {
            window.write_app_id(member.original.as_deref())?;
            if window.is_current()? {
                ensure!(
                    window.read_app_id()? == member.original,
                    "Windows did not restore the original taskbar identity."
                );
            }
        }
        Ok(())
    }
}

// The writer holds an exclusive lock for the lifetime of an active group.
// After it exits, the helper or a later WITS process can acquire that lock.
pub(super) struct RecoveryJournal {
    path: PathBuf,
    file: File,
}

impl RecoveryJournal {
    pub(super) fn write(directory: &Path, activation: Uuid, plan: &RecoveryPlan) -> Result<Self> {
        fs::create_dir_all(directory)?;
        let path = directory.join(format!("{activation}.json"));
        let temporary = tempfile::NamedTempFile::new_in(directory)?;
        FileExt::lock_exclusive(temporary.as_file())?;
        serde_json::to_writer(temporary.as_file(), plan)?;
        temporary.as_file().sync_all()?;
        let file = temporary.persist_noclobber(&path)?;
        Ok(Self { path, file })
    }

    fn open(path: &Path) -> Result<Option<Self>> {
        let file = match OpenOptions::new().read(true).write(true).open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        match FileExt::try_lock_exclusive(&file) {
            Ok(()) => Ok(Some(Self {
                path: path.to_owned(),
                file,
            })),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }

    // Keep unfinished records for a retry. The exclusive lock serializes a
    // surviving helper with Restore all in a newly launched workspace.
    fn restore(&self) -> Result<()> {
        let activation =
            journal_activation(&self.path).context("Invalid taskbar recovery filename.")?;
        let plan: RecoveryPlan = match File::open(self.path.with_extension("members")) {
            Ok(snapshot) => serde_json::from_reader(snapshot)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                serde_json::from_reader(&self.file)?
            }
            Err(error) => return Err(error.into()),
        };
        ensure!(
            plan.group_app_id == activation_app_id(activation),
            "Invalid taskbar recovery identity."
        );
        plan.restore()?;
        self.clear()
    }

    // Keep the activation's original journal locked while atomically publishing
    // the expanded recovery plan for the same Windows taskbar identity.
    pub(super) fn update_members(&self, plan: &RecoveryPlan) -> Result<()> {
        let directory = self
            .path
            .parent()
            .context("Missing taskbar recovery directory.")?;
        let temporary = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer(temporary.as_file(), plan)?;
        temporary.as_file().sync_all()?;
        temporary.persist(self.path.with_extension("members"))?;
        Ok(())
    }

    pub(super) fn clear(&self) -> Result<()> {
        for path in [self.path.with_extension("members"), self.path.clone()] {
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

fn journal_activation(path: &Path) -> Option<Uuid> {
    if path.extension()?.to_str()? != "json" {
        return None;
    }
    Uuid::parse_str(path.file_stem()?.to_str()?).ok()
}

// Skip live writers and attempt every unlocked journal. A failed recovery
// leaves the original identities available for a later Restore all.
pub(super) fn restore_orphans(directory: &Path) -> Result<()> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let mut first_error = None;
    for entry in entries {
        let result = (|| -> Result<()> {
            let path = entry?.path();
            if journal_activation(&path).is_some()
                && let Some(journal) = RecoveryJournal::open(&path)?
            {
                journal.restore()?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(Ok(()), Err)
}

// Only the writer keeps the pipe's write end. After a crash Windows closes it,
// and the helper can restore without a cleanup callback in the writer process.
pub(super) struct RecoveryProcess {
    child: Child,
    _lifetime: ChildStdin,
}

impl RecoveryProcess {
    pub(super) fn start(journal: &RecoveryJournal) -> Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg(WORKER_ARGUMENT)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Could not launch taskbar crash recovery.")?;

        // Wait for the helper to receive the journal path and initialize COM before
        // any property changes. Bound the wait if the helper cannot start.
        match Self::prepare(&mut child, &journal.path) {
            Ok(lifetime) => Ok(Self {
                child,
                _lifetime: lifetime,
            }),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                Err(error.context("Taskbar crash recovery did not start."))
            }
        }
    }

    fn prepare(child: &mut Child, journal: &Path) -> Result<ChildStdin> {
        let mut lifetime = child.stdin.take().context("Missing recovery input pipe.")?;
        let mut reply = child
            .stdout
            .take()
            .context("Missing recovery reply pipe.")?;
        let (ready, receiver) = mpsc::sync_channel(1);
        let path = serde_json::to_vec(journal)?;
        // Send and read on the waiter thread so either blocked pipe respects the
        // startup timeout.
        std::thread::Builder::new().spawn(move || {
            let result = (|| -> Result<ChildStdin> {
                lifetime.write_all(&path)?;
                lifetime.write_all(b"\n")?;
                let mut marker = [0];
                reply.read_exact(&mut marker)?;
                ensure!(marker == [1], "Invalid taskbar recovery reply.");
                Ok(lifetime)
            })();
            let _ = ready.send(result);
        })?;
        receiver.recv_timeout(READY_TIMEOUT)?
    }

    pub(super) fn is_running(&mut self) -> io::Result<bool> {
        Ok(self.child.try_wait()?.is_none())
    }
}

// The worker has no Tauri window. It reads the journal path, acknowledges readiness,
// then waits for EOF. A brief retry covers transient Shell failures at exit.
pub(super) fn run_worker() -> Result<()> {
    let mut input = io::stdin().lock();
    let mut encoded = String::new();
    input.read_line(&mut encoded)?;
    let path: PathBuf = serde_json::from_str(&encoded)?;
    ensure!(
        journal_activation(&path).is_some() && path.is_file(),
        "Missing taskbar recovery journal."
    );
    native::with_com(|| {
        let mut output = io::stdout().lock();
        output.write_all(&[1])?;
        output.flush()?;
        drop(output);
        // The writer is unreachable after EOF or a failed read. Either case
        // calls for restoration once the journal has been acknowledged.
        let _ = io::copy(&mut input, &mut io::sink());
        // Pipe closure can arrive just before the writer releases the file
        // lock. Reload on every attempt and leave the record on any failure.
        for attempt in 0..3 {
            match RecoveryJournal::open(&path).and_then(|journal| match journal {
                Some(journal) => journal.restore().map(|()| true),
                None => Ok(!path.try_exists()?),
            }) {
                Ok(true) => return Ok(()),
                Err(error) if attempt == 2 => return Err(error),
                _ => std::thread::sleep(Duration::from_millis(150)),
            }
        }
        anyhow::bail!("Taskbar recovery journal is still locked.");
    })
}
