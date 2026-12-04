//! Owns active native taskbar groups and exposes the first Windows grouping operations.

mod native;
mod projects;
mod recovery;
mod tray;

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use self::native::WindowIdentity;
use self::recovery::{Member, RecoveryJournal, RecoveryPlan, RecoveryProcess};

#[derive(Default)]
pub(crate) struct TaskbarState {
    groups: Mutex<HashMap<Uuid, Group>>,
    exiting: AtomicBool,
}

// A single assigned window keeps its normal Windows identity.
enum Group {
    Single(WindowIdentity),
    Grouped(ActiveGroup),
}

struct ActiveGroup {
    plan: RecoveryPlan,
    recovery: RecoveryProcess,
    journal: RecoveryJournal,
    saved: bool,
}

// Report whether the current process still owns any of a saved project's windows.
#[derive(Serialize)]
pub(crate) struct SavedProject {
    #[serde(flatten)]
    project: projects::Project,
    active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WindowChoice {
    // Keeping the identity opaque avoids rounding process timestamps in JS.
    id: String,
    title: String,
    app_name: Option<String>,
    group_id: Option<Uuid>,
    grouped: bool,
}

// The hidden helper uses this entry before Tauri starts, so it never opens a
// second WITS window or receives the general workspace capabilities.
pub(crate) fn recovery_worker_exit_code() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(recovery::WORKER_ARGUMENT))
        || args.next().is_some()
    {
        return None;
    }
    Some(match recovery::run_worker() {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error:#}");
            1
        }
    })
}

impl TaskbarState {
    // The exit gate prevents a queued grouping command from applying after
    // shutdown restoration, even if it started before Quit was clicked.
    fn begin_exit(&self) -> bool {
        !self.exiting.swap(true, Ordering::SeqCst)
    }

    fn cancel_exit(&self) {
        self.exiting.store(false, Ordering::SeqCst);
    }

    fn has_active_groups(&self) -> Result<bool> {
        let groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        Ok(groups.values().any(|group| match group {
            Group::Single(_) => false,
            Group::Grouped(active) => active.surviving_windows().take(2).count() == 2,
        }))
    }

    // Derive selected-window eligibility from the native group state so the
    // editor can reopen without losing access to its existing assignments.
    fn windows(&self) -> Result<Vec<WindowChoice>> {
        let groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        let mut memberships = HashMap::new();
        for (&id, group) in groups.iter() {
            match group {
                Group::Single(window) => {
                    memberships.insert(*window, (id, false));
                }
                Group::Grouped(group) => {
                    memberships.extend(
                        group
                            .plan
                            .members
                            .iter()
                            .map(|member| (member.window, (id, true))),
                    );
                }
            }
        }
        native::list()?
            .into_iter()
            .map(|(window, title)| {
                let membership = memberships.get(&window);
                Ok(WindowChoice {
                    id: serde_json::to_string(&window)?,
                    title,
                    app_name: window.app_name(),
                    group_id: membership.map(|(id, _)| *id),
                    grouped: membership.is_some_and(|(_, grouped)| *grouped),
                })
            })
            .collect()
    }

    // Resolve every selection and arm recovery before changing any window.
    fn apply(
        &self,
        mut windows: Vec<WindowIdentity>,
        project_id: Option<Uuid>,
        recovery_directory: &Path,
    ) -> Result<Uuid> {
        ensure!(!windows.is_empty(), "Select at least one open window.");
        let unique: HashSet<_> = windows.iter().copied().collect();
        ensure!(
            unique.len() == windows.len(),
            "Select each window only once."
        );
        let mut groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        ensure!(
            !self.exiting.load(Ordering::SeqCst),
            "WITS Tools is quitting."
        );
        let group_id = project_id.unwrap_or_else(Uuid::new_v4);
        match groups.get(&group_id) {
            Some(Group::Single(window)) if window.is_current()? && !unique.contains(window) => {
                windows.push(*window);
            }
            Some(Group::Grouped(group)) => {
                ensure!(
                    group.surviving_windows().next().is_none(),
                    "Restore this project before choosing its windows again."
                );
                groups.remove(&group_id);
            }
            _ => {}
        }
        ensure!(windows.len() >= 2, "Select at least two open windows.");
        native::with_com(|| {
            // A previous writer may have died with no helper left. Recover its
            // windows before taking originals for a new activation.
            recovery::restore_orphans(recovery_directory)?;
            let mut members = Vec::with_capacity(windows.len());
            for window in windows {
                ensure!(
                    window.is_current()? && window.is_selectable(),
                    "A selected window is no longer eligible for taskbar grouping."
                );
                ensure!(
                    !groups
                        .iter()
                        .any(|(id, group)| *id != group_id && group.contains(window)),
                    "A selected window already belongs to an active taskbar group."
                );
                let original = window.read_app_id()?;
                // Identify the blocked selection without exposing the Shell
                // property value or removing an override with no saved original.
                if original.as_deref().is_some_and(recovery::is_group_app_id) {
                    anyhow::bail!(
                        "orphaned_taskbar_window:{}",
                        serde_json::to_string(&window)?
                    );
                }
                members.push(Member { window, original });
            }

            let activation = Uuid::new_v4();
            let plan = RecoveryPlan {
                // Use a fresh shell identity for each activation, so a helper
                // still exiting from an earlier activation cannot restore this one.
                group_app_id: recovery::activation_app_id(activation),
                members,
            };
            let journal = RecoveryJournal::write(recovery_directory, activation, &plan)?;
            let recovery = match RecoveryProcess::start(&journal) {
                Ok(recovery) => recovery,
                Err(error) => {
                    let _ = journal.clear();
                    return Err(error);
                }
            };
            let mut group = ActiveGroup {
                plan,
                recovery,
                journal,
                saved: project_id.is_some(),
            };
            if let Err(error) = group.apply() {
                if let Err(rollback) = group.restore() {
                    // Retain the recovery plan so Restore all can retry and the
                    // helper can still recover after process exit.
                    groups.insert(group_id, Group::Grouped(group));
                    return Err(
                        error.context(format!("Taskbar rollback was incomplete: {rollback:#}"))
                    );
                }
                return Err(error);
            }
            groups.insert(group_id, Group::Grouped(group));
            Ok(group_id)
        })
    }

    // A failed restore retains its plan for a later retry. Bulk restore still
    // attempts every group so one inaccessible window does not block the rest.
    fn restore(&self, only: Option<Uuid>, recovery_directory: &Path) -> Result<()> {
        let mut groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        native::with_com(|| {
            let mut first_error = None;
            groups.retain(|id, group| {
                if only.is_some_and(|target| *id != target) {
                    return true;
                }
                let Group::Grouped(group) = group else {
                    return false;
                };
                match group.restore() {
                    Ok(()) => false,
                    Err(error) => {
                        first_error.get_or_insert(error);
                        true
                    }
                }
            });
            if only.is_none()
                && let Err(error) = recovery::restore_orphans(recovery_directory)
            {
                first_error.get_or_insert(error);
            }
            first_error.map_or(Ok(()), Err)
        })
    }

    // Reconcile live handles independently of the editor's lifecycle. A failed
    // restore keeps the group and its recovery record for the next pass.
    fn reconcile(&self) {
        let Ok(mut groups) = self.groups.try_lock() else {
            return;
        };
        if groups.is_empty() {
            return;
        }
        let _ = native::with_com(|| {
            groups.retain(|_, group| {
                let active = match group {
                    Group::Single(window) => return window.is_current().unwrap_or(true),
                    Group::Grouped(active) => active,
                };
                let first = {
                    let mut surviving = active.surviving_windows();
                    let first = surviving.next();
                    if surviving.next().is_some() {
                        return true;
                    }
                    first
                };
                if active.restore().is_err() {
                    return true;
                }
                if let Some(window) = first.filter(|_| active.saved) {
                    *group = Group::Single(window);
                    return true;
                }
                false
            });
            Ok(())
        });
    }
}

impl Group {
    fn contains(&self, window: WindowIdentity) -> bool {
        match self {
            Self::Single(member) => *member == window,
            Self::Grouped(group) => group
                .plan
                .members
                .iter()
                .any(|member| member.window == window),
        }
    }
}

impl ActiveGroup {
    // Keep the on-disk record until every surviving member verifies restoration.
    fn restore(&self) -> Result<()> {
        self.plan.restore()?;
        self.journal.clear()
    }

    // Treat an inaccessible window as surviving so a new activation never
    // discards a recovery plan that may still have work to do.
    fn surviving_windows(&self) -> impl Iterator<Item = WindowIdentity> + '_ {
        self.plan
            .members
            .iter()
            .map(|member| member.window)
            .filter(|window| window.is_current().unwrap_or(true))
    }

    // Revalidate each member immediately before changing it, and verify the
    // property after writing so the caller can roll back a partial application.
    fn apply(&mut self) -> Result<()> {
        for member in &self.plan.members {
            let window = member.window;
            ensure!(
                self.recovery.is_running()?,
                "Taskbar crash recovery exited unexpectedly."
            );
            ensure!(
                window.is_current()?
                    && window.is_selectable()
                    && window.read_app_id()? == member.original,
                "A selected window changed before it could be grouped."
            );
            window.write_app_id(Some(&self.plan.group_app_id))?;
            ensure!(
                window.is_current()?
                    && window.read_app_id()?.as_deref() == Some(self.plan.group_app_id.as_slice()),
                "Windows did not retain the project taskbar identity."
            );
        }
        ensure!(
            self.recovery.is_running()?,
            "Taskbar crash recovery exited unexpectedly."
        );
        Ok(())
    }
}

// Only check assigned windows here. The visible editor enumerates open windows
// separately, so idle work stays small and grouping continues across navigation.
pub(crate) fn monitor_membership(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let handle = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                handle.state::<TaskbarState>().reconcile();
            })
            .await;
        }
    });
}

// Keep native enumeration and COM work off the webview event loop. These
// commands are reachable through the main-window IPC path only.
async fn run<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("{error:#}"))
}

#[tauri::command]
pub(crate) async fn taskbar_list_windows(app: AppHandle) -> Result<Vec<WindowChoice>, String> {
    run(move || app.state::<TaskbarState>().windows()).await
}

#[tauri::command]
pub(crate) async fn taskbar_list_projects(app: AppHandle) -> Result<Vec<SavedProject>, String> {
    run(move || {
        let projects = projects::load(&app.path().app_local_data_dir()?)?;
        let state = app.state::<TaskbarState>();
        let groups = state
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        Ok(projects
            .into_iter()
            .map(|project| {
                let active = matches!(groups.get(&project.id), Some(Group::Grouped(_)));
                SavedProject { project, active }
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_create_project(app: AppHandle, name: String) -> Result<Uuid, String> {
    run(move || Ok(projects::create(&app.path().app_local_data_dir()?, &name)?.id)).await
}

#[tauri::command]
pub(crate) async fn taskbar_apply_group(
    app: AppHandle,
    window_ids: Vec<String>,
    project_id: Option<Uuid>,
) -> Result<Uuid, String> {
    run(move || {
        // Validate the saved ID before a native window can be changed.
        if let Some(id) = project_id {
            ensure!(
                projects::load(&app.path().app_local_data_dir()?)?
                    .iter()
                    .any(|project| project.id == id),
                "The selected taskbar project no longer exists."
            );
        }
        let windows = window_ids
            .iter()
            .map(|id| serde_json::from_str(id).context("Invalid taskbar window identity."))
            .collect::<Result<Vec<_>>>()?;
        let directory = recovery_directory(&app)?;
        app.state::<TaskbarState>()
            .apply(windows, project_id, &directory)
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_restore_group(app: AppHandle, group_id: Uuid) -> Result<(), String> {
    run(move || {
        let directory = recovery_directory(&app)?;
        app.state::<TaskbarState>()
            .restore(Some(group_id), &directory)
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_restore_all(app: AppHandle) -> Result<(), String> {
    run(move || {
        let directory = recovery_directory(&app)?;
        app.state::<TaskbarState>().restore(None, &directory)
    })
    .await
}

fn recovery_directory(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("taskbar-recovery"))
}

// A development session or process-tree shutdown may stop both the writer
// and its helper. Retry the durable records on launch without blocking the
// window or restoring any group whose writer still holds its journal lock.
pub(crate) fn recover_on_startup(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let result = recovery_directory(&app)
            .and_then(|directory| native::with_com(|| recovery::restore_orphans(&directory)));
        if let Err(error) = result {
            let _ = writeln!(
                std::io::stderr(),
                "Could not finish taskbar recovery on launch: {error:#}"
            );
        }
    });
}

// Keep the existing standalone close behavior if tray initialization fails.
pub(crate) fn install_tray(app: &AppHandle) {
    if let Err(error) = tray::install(app) {
        let _ = writeln!(
            std::io::stderr(),
            "Could not initialize the WITS Tools tray: {error}"
        );
    }
}

#[tauri::command]
pub(crate) async fn taskbar_finish_close(app: AppHandle, quit: bool) -> Result<(), String> {
    run(move || tray::finish_close(&app, quit)).await
}
