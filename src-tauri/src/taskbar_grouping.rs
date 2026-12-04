//! Owns active native taskbar groups and exposes the first Windows grouping operations.

mod native;
mod recovery;

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::sync::Mutex;

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use self::native::WindowIdentity;
use self::recovery::{Member, RecoveryPlan, RecoveryProcess};

#[derive(Default)]
pub(crate) struct TaskbarState(Mutex<HashMap<Uuid, ActiveGroup>>);

struct ActiveGroup {
    plan: RecoveryPlan,
    recovery: RecoveryProcess,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WindowChoice {
    // Keeping the identity opaque avoids rounding process timestamps in JS.
    id: String,
    title: String,
    app_name: Option<String>,
    group_id: Option<Uuid>,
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
    // Derive selected-window eligibility from the native group state so the
    // editor can reopen without losing access to its existing assignments.
    fn windows(&self) -> Result<Vec<WindowChoice>> {
        let groups = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        let memberships: HashMap<_, _> = groups
            .iter()
            .flat_map(|(id, group)| group.plan.members.iter().map(|member| (member.window, *id)))
            .collect();
        native::list()?
            .into_iter()
            .map(|(window, title)| {
                Ok(WindowChoice {
                    id: serde_json::to_string(&window)?,
                    title,
                    app_name: window.app_name(),
                    group_id: memberships.get(&window).copied(),
                })
            })
            .collect()
    }

    // Resolve every selection and arm recovery before changing any window.
    fn apply(&self, windows: Vec<WindowIdentity>) -> Result<Uuid> {
        ensure!(windows.len() >= 2, "Select at least two open windows.");
        let unique: HashSet<_> = windows.iter().copied().collect();
        ensure!(
            unique.len() == windows.len(),
            "Select each window only once."
        );
        let mut groups = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        native::with_com(|| {
            let mut members = Vec::with_capacity(windows.len());
            for window in windows {
                ensure!(
                    window.is_current()? && window.is_selectable(),
                    "A selected window is no longer eligible for taskbar grouping."
                );
                ensure!(
                    !groups.values().any(|group| group
                        .plan
                        .members
                        .iter()
                        .any(|member| member.window == window)),
                    "A selected window already belongs to an active taskbar group."
                );
                members.push(Member {
                    window,
                    original: window.read_app_id()?,
                });
            }

            let group_id = Uuid::new_v4();
            let plan = RecoveryPlan {
                group_app_id: format!("WitsTools.Taskbar.Project.{}", group_id.simple())
                    .encode_utf16()
                    .collect(),
                members,
            };
            let recovery = RecoveryProcess::start(&plan)?;
            let mut group = ActiveGroup { plan, recovery };
            if let Err(error) = group.apply() {
                if let Err(rollback) = group.plan.restore() {
                    // Retain the recovery plan so Restore all can retry and the
                    // helper can still recover after process exit.
                    groups.insert(group_id, group);
                    return Err(
                        error.context(format!("Taskbar rollback was incomplete: {rollback:#}"))
                    );
                }
                return Err(error);
            }
            groups.insert(group_id, group);
            Ok(group_id)
        })
    }

    // A failed restore retains its plan for a later retry. Bulk restore still
    // attempts every group so one inaccessible window does not block the rest.
    fn restore(&self, only: Option<Uuid>) -> Result<()> {
        let mut groups = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        native::with_com(|| {
            let mut first_error = None;
            groups.retain(|id, group| {
                if only.is_some_and(|target| *id != target) {
                    return true;
                }
                match group.plan.restore() {
                    Ok(()) => false,
                    Err(error) => {
                        first_error.get_or_insert(error);
                        true
                    }
                }
            });
            first_error.map_or(Ok(()), Err)
        })
    }
}

impl ActiveGroup {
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
pub(crate) async fn taskbar_apply_group(
    app: AppHandle,
    window_ids: Vec<String>,
) -> Result<Uuid, String> {
    run(move || {
        let windows = window_ids
            .iter()
            .map(|id| serde_json::from_str(id).context("Invalid taskbar window identity."))
            .collect::<Result<Vec<_>>>()?;
        app.state::<TaskbarState>().apply(windows)
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_restore_group(app: AppHandle, group_id: Uuid) -> Result<(), String> {
    run(move || app.state::<TaskbarState>().restore(Some(group_id))).await
}

#[tauri::command]
pub(crate) async fn taskbar_restore_all(app: AppHandle) -> Result<(), String> {
    run(move || app.state::<TaskbarState>().restore(None)).await
}
