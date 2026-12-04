//! Keeps a copy of the original window identities in a process that outlives the writer.

use std::io::{self, BufRead, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use super::native::{self, WindowIdentity};

pub(super) const WORKER_ARGUMENT: &str = "--taskbar-recovery-worker";
const READY_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Deserialize, Serialize)]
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
        let mut first_error = None;
        for member in &self.members {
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

// Only the writer keeps the pipe's write end. After a crash Windows closes it,
// and the helper can restore without a cleanup callback in the writer process.
pub(super) struct RecoveryProcess {
    child: Child,
    _lifetime: ChildStdin,
}

impl RecoveryProcess {
    pub(super) fn start(plan: &RecoveryPlan) -> Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg(WORKER_ARGUMENT)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Could not launch taskbar crash recovery.")?;

        // Wait for the helper to deserialize the plan and initialize COM before
        // any property changes. Bound the wait if the helper cannot start.
        match Self::prepare(&mut child, plan) {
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

    fn prepare(child: &mut Child, plan: &RecoveryPlan) -> Result<ChildStdin> {
        let mut lifetime = child.stdin.take().context("Missing recovery input pipe.")?;
        let mut reply = child
            .stdout
            .take()
            .context("Missing recovery reply pipe.")?;
        let (ready, receiver) = mpsc::sync_channel(1);
        let plan = serde_json::to_vec(plan)?;
        // Send and read on the waiter thread so either blocked pipe respects the
        // timeout, including when a large plan exceeds the pipe buffer.
        std::thread::Builder::new().spawn(move || {
            let result = (|| -> Result<ChildStdin> {
                lifetime.write_all(&plan)?;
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

// The worker has no Tauri window. It reads one plan, acknowledges readiness,
// then waits for EOF. A brief retry covers transient Shell failures at exit.
pub(super) fn run_worker() -> Result<()> {
    let mut input = io::stdin().lock();
    let mut encoded = String::new();
    input.read_line(&mut encoded)?;
    let plan: RecoveryPlan = serde_json::from_str(&encoded)?;
    native::with_com(|| {
        let mut output = io::stdout().lock();
        output.write_all(&[1])?;
        output.flush()?;
        drop(output);
        // The writer is unreachable after EOF or a failed read. Either case
        // calls for restoration once the plan has been acknowledged.
        let _ = io::copy(&mut input, &mut io::sink());
        for _ in 0..2 {
            if plan.restore().is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        plan.restore()
    })
}
