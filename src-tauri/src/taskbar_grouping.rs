//! Owns active native taskbar groups and exposes the first Windows grouping operations.

mod native;
mod projects;
mod recovery;
mod tray;
pub(crate) mod wheel;

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use self::native::WindowIdentity;
use self::recovery::{Member, RecoveryJournal, RecoveryPlan, RecoveryProcess};

const RECOVERY_DIRECTORY: &str = "taskbar-recovery";

#[derive(Default)]
pub(crate) struct TaskbarState {
    groups: Mutex<HashMap<Uuid, Group>>,
    exiting: AtomicBool,
    startup_finished: AtomicBool,
}

// A single assigned window keeps its normal Windows identity.
enum Group {
    Single(WindowIdentity),
    Grouped(ActiveGroup),
}

enum GroupRequest {
    Select(Vec<WindowIdentity>, Option<Uuid>),
    Resume(Uuid, bool),
}

// Saved projects can pause with their assignments intact or explicitly forget them.
enum SavedRestore<'a> {
    Pause(&'a Path),
    Forget(&'a Path, Uuid),
}

struct ActiveGroup {
    plan: RecoveryPlan,
    recovery: RecoveryProcess,
    journal: RecoveryJournal,
    saved: bool,
}

// Report whether the current process still owns any of a saved project's windows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedProject {
    id: Uuid,
    name: String,
    active: bool,
    paused: bool,
    ambiguous_window_count: usize,
    assigned_window_ids: Vec<String>,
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
    elevated: bool,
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
    fn wheel_counts(&self) -> Result<HashMap<Uuid, usize>> {
        let groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        // The wheel switches windows regardless of their native taskbar identity.
        Ok(groups
            .iter()
            .filter_map(|(&id, group)| {
                let available = |window: WindowIdentity| {
                    window.is_current().unwrap_or(false) && window.is_selectable()
                };
                let count = match group {
                    Group::Single(window) => usize::from(available(*window)),
                    Group::Grouped(group) => group
                        .plan
                        .members
                        .iter()
                        .filter(|member| available(member.window))
                        .count(),
                };
                (count > 0).then_some((id, count))
            })
            .collect())
    }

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

    fn activate_member(&self, group_id: Uuid, window: WindowIdentity) -> Result<()> {
        let groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        let Some(group) = groups.get(&group_id) else {
            anyhow::bail!("taskbar_window_unavailable");
        };
        Self::activate_group_window(group, window)
    }

    // Recheck live membership when the wheel selection is made.
    fn activate_only_member(&self, group_id: Uuid) -> Result<bool> {
        let groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        let Some(group) = groups.get(&group_id) else {
            return Ok(false);
        };
        let window = match group {
            Group::Single(window) => *window,
            Group::Grouped(group) => {
                let mut members = group
                    .surviving_windows()
                    .filter(|window| window.is_selectable());
                match (members.next(), members.next()) {
                    (Some(window), None) => window,
                    _ => return Ok(false),
                }
            }
        };
        Self::activate_group_window(group, window)?;
        Ok(true)
    }

    fn activate_group_window(group: &Group, window: WindowIdentity) -> Result<()> {
        ensure!(
            group.contains(window) && window.is_current()? && window.is_selectable(),
            "taskbar_window_unavailable"
        );
        // Single assignments have no WITS AppUserModelID to verify.
        let Group::Grouped(group) = group else {
            return window.activate();
        };
        native::with_com(|| {
            ensure!(
                window.read_app_id()?.as_deref() == Some(group.plan.group_app_id.as_slice()),
                "taskbar_window_unavailable"
            );
            window.activate()
        })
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
        let own_integrity = native::process_integrity(std::process::id());
        let mut elevated = HashMap::new();
        native::list()?
            .into_iter()
            .map(|(window, title)| {
                let membership = memberships.get(&window);
                let elevated = *elevated.entry(window.process_id).or_insert_with(|| {
                    own_integrity
                        .zip(native::process_integrity(window.process_id))
                        .is_some_and(|(own, target)| target > own)
                });
                Ok(WindowChoice {
                    id: serde_json::to_string(&window)?,
                    title,
                    app_name: window.app_name(),
                    group_id: membership.map(|(id, _)| *id),
                    grouped: membership.is_some_and(|(_, grouped)| *grouped),
                    elevated,
                })
            })
            .collect()
    }

    // Resolve every selection and arm recovery before changing any window.
    fn apply(&self, request: GroupRequest, data_directory: &Path) -> Result<Uuid> {
        let mut groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        ensure!(
            !self.exiting.load(Ordering::SeqCst),
            "WITS Tools is quitting."
        );
        let (mut windows, project_id, remember) = match request {
            GroupRequest::Select(windows, project_id) => {
                ensure!(!windows.is_empty(), "Select at least one open window.");
                if let Some(id) = project_id {
                    let project = projects::load(data_directory)?
                        .into_iter()
                        .find(|project| project.id == id)
                        .context("The selected taskbar project no longer exists.")?;
                    ensure!(!project.paused, "Resume the project before adding windows.");
                }
                (windows, project_id, true)
            }
            GroupRequest::Resume(id, explicit) => {
                // Reload under the group lock so a concurrent Restore cannot
                // be undone by an earlier startup snapshot.
                let Some(project) = projects::load(data_directory)?
                    .into_iter()
                    .find(|project| project.id == id)
                else {
                    return Ok(id);
                };
                if project.paused {
                    if !explicit {
                        return Ok(id);
                    }
                    projects::set_paused(data_directory, Some(id), false)?;
                }
                let mut seen = HashSet::new();
                let mut windows = Vec::new();
                for window in project.members {
                    if seen.insert(window)
                        && window.is_current().unwrap_or(false)
                        && window.is_selectable()
                        && !groups
                            .iter()
                            .any(|(owner, group)| *owner != id && group.contains(window))
                    {
                        windows.push(window);
                    }
                }
                if windows.is_empty() {
                    return Ok(id);
                }
                if windows.len() == 1 && !matches!(groups.get(&id), Some(Group::Grouped(_))) {
                    if let Some(window) = windows.pop() {
                        groups.insert(id, Group::Single(window));
                    }
                    return Ok(id);
                }
                (windows, Some(id), false)
            }
        };
        let unique: HashSet<_> = windows.iter().copied().collect();
        ensure!(
            unique.len() == windows.len(),
            "Select each window only once."
        );
        let group_id = project_id.unwrap_or_else(Uuid::new_v4);
        let existing_count = match groups.get(&group_id) {
            Some(Group::Single(window)) if window.is_current()? && !unique.contains(window) => {
                windows.push(*window);
                0
            }
            Some(Group::Grouped(group)) => {
                windows.retain(|window| {
                    !group
                        .plan
                        .members
                        .iter()
                        .any(|member| member.window == *window)
                });
                if windows.is_empty() {
                    return Ok(group_id);
                }
                group.surviving_windows().take(2).count()
            }
            _ => 0,
        };
        let single_assignment = windows.len() + existing_count == 1 && project_id.is_some();
        ensure!(
            single_assignment || windows.len() + existing_count >= 2,
            "Select at least two open windows to group."
        );
        let recovery_directory = data_directory.join(RECOVERY_DIRECTORY);
        native::with_com(|| {
            // A previous writer may have died with no helper left. Recover its
            // windows before taking originals for a new activation.
            recovery::restore_orphans(&recovery_directory)?;
            let mut members = Vec::with_capacity(windows.len());
            let own_integrity = native::process_integrity(std::process::id());
            for window in windows {
                ensure!(
                    !own_integrity
                        .zip(native::process_integrity(window.process_id))
                        .is_some_and(|(own, target)| target > own),
                    "taskbar_window_elevated"
                );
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
                members.push(Member {
                    window,
                    original: window.read_app_id()?,
                });
            }
            Self::recover_selected_identities(&groups, &recovery_directory, &mut members)?;
            if single_assignment {
                let window = members[0].window;
                if let Some(Group::Grouped(group)) = groups.get(&group_id) {
                    group.restore()?;
                }
                if remember {
                    projects::save_members(data_directory, group_id, vec![window])
                        .context("Could not remember the project’s selected window.")?;
                }
                groups.insert(group_id, Group::Single(window));
                return Ok(group_id);
            }
            if let Some(Group::Grouped(group)) = groups.get_mut(&group_id) {
                group.add_members(members, remember.then_some((data_directory, group_id)))?;
                return Ok(group_id);
            }

            let activation = Uuid::new_v4();
            let plan = RecoveryPlan {
                // Use a fresh shell identity for each activation, so a helper
                // still exiting from an earlier activation cannot restore this one.
                group_app_id: recovery::activation_app_id(activation),
                members,
            };
            let journal = RecoveryJournal::write(&recovery_directory, activation, &plan)?;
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
            let result = group.apply().and_then(|()| {
                if let Some(id) = project_id.filter(|_| remember) {
                    ActiveGroup::remember_plan(&group.plan, data_directory, id)?;
                }
                Ok(())
            });
            if let Err(error) = result {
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

    fn recover_selected_identities(
        groups: &HashMap<Uuid, Group>,
        directory: &Path,
        members: &mut [Member],
    ) -> Result<()> {
        let mut stale_candidates = members
            .iter_mut()
            .filter(|member| {
                member
                    .original
                    .as_deref()
                    .is_some_and(recovery::is_group_app_id)
            })
            .peekable();
        if stale_candidates.peek().is_none() {
            return Ok(());
        }
        ensure!(
            !native::has_other_wits_process()?,
            "taskbar_recovery_peer_running"
        );
        let active = Self::active_app_ids(groups);
        for member in stale_candidates {
            recovery::reset_missing_identity(member.window, directory, &active)?;
            member.original = member.window.read_app_id()?;
            ensure!(
                !member
                    .original
                    .as_deref()
                    .is_some_and(recovery::is_group_app_id),
                "taskbar_recovery_identity_still_owned"
            );
        }
        Ok(())
    }

    fn active_app_ids(groups: &HashMap<Uuid, Group>) -> HashSet<Vec<u16>> {
        groups
            .values()
            .filter_map(|group| match group {
                Group::Grouped(group) => Some(group.plan.group_app_id.clone()),
                Group::Single(_) => None,
            })
            .collect()
    }

    // Serialize membership edits with grouping, reconciliation, and restoration.
    fn remove_member(&self, id: Uuid, window: WindowIdentity, directory: &Path) -> Result<()> {
        let mut groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        let group = groups
            .get_mut(&id)
            .filter(|group| group.contains(window))
            .context("taskbar_window_unavailable")?;
        let remaining = match group {
            Group::Single(_) => {
                projects::remove_member(directory, id, window)?;
                None
            }
            Group::Grouped(group) => {
                let remaining = native::with_com(|| group.remove_member(window, directory, id))?;
                if remaining.len() >= 2 {
                    group.plan.members.retain(|member| member.window != window);
                    return Ok(());
                }
                remaining.first().copied().filter(|_| group.saved)
            }
        };
        // Dropping an active group releases the recovery worker and its journal.
        if let Some(window) = remaining {
            groups.insert(id, Group::Single(window));
        } else {
            groups.remove(&id);
        }
        Ok(())
    }

    // Keep grouping serialized through deletion. If Windows cannot restore the
    // taskbar buttons, leave the saved project and recovery plan available.
    fn delete_project(&self, id: Uuid, directory: &Path) -> Result<()> {
        let mut groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        if let Some(Group::Grouped(group)) = groups.get(&id) {
            native::with_com(|| group.restore()).context("taskbar_project_restore_failed")?;
        }
        groups.remove(&id);
        projects::delete(directory, id)
    }

    // A failed restore retains its plan for a later retry. Bulk restore still
    // attempts every group so one inaccessible window does not block the rest.
    fn restore(
        &self,
        only: Option<Uuid>,
        recovery_directory: &Path,
        saved: Option<SavedRestore<'_>>,
    ) -> Result<()> {
        let mut groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        // Record the user's intent before releasing the shell override. Automatic
        // recovery must not reactivate a project after a successful pause.
        let mut first_error = match saved {
            Some(SavedRestore::Pause(directory)) => {
                projects::set_paused(directory, only, true).err()
            }
            Some(SavedRestore::Forget(directory, id)) => {
                projects::forget_members(directory, id).err()
            }
            None => None,
        };
        native::with_com(|| {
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

    // Hold the group lock through the scan so this process cannot activate a
    // group between identifying an orphan and clearing its override.
    fn reset_missing_identities(&self, directory: &Path) -> Result<()> {
        let groups = self
            .groups
            .lock()
            .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
        if native::has_other_wits_process()? {
            return Ok(());
        }
        let active = Self::active_app_ids(&groups);
        native::with_com(|| {
            let mut first_error = None;
            for window in native::recovery_windows()? {
                if let Err(error) = recovery::reset_missing_identity(window, directory, &active) {
                    first_error.get_or_insert(error);
                }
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

    // Keep trying saved projects even when none of them currently owns a live window.
    fn reconnect(&self, directory: &Path) -> Result<()> {
        if !self.startup_finished.load(Ordering::Acquire)
            || self.exiting.load(Ordering::SeqCst)
            || native::has_other_wits_process()?
        {
            return Ok(());
        }
        let projects = {
            let _groups = self
                .groups
                .lock()
                .map_err(|_| anyhow::anyhow!("Taskbar grouping state is unavailable."))?;
            projects::refresh_members(directory)?
        };
        for project in projects
            .into_iter()
            .filter(|project| !project.paused && !project.members.is_empty())
        {
            if let Err(error) = self.apply(GroupRequest::Resume(project.id, false), directory) {
                let _ = writeln!(
                    std::io::stderr(),
                    "Could not reconnect taskbar project “{}”: {error:#}",
                    project.name
                );
            }
        }
        Ok(())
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
    // Restore the chosen window, or all members if the native group is ending.
    // Retain the recovery snapshot until the membership edit has been saved.
    fn remove_member(
        &mut self,
        window: WindowIdentity,
        directory: &Path,
        id: Uuid,
    ) -> Result<Vec<WindowIdentity>> {
        let remaining: Vec<_> = self
            .surviving_windows()
            .filter(|member| *member != window)
            .collect();
        let restoring: Vec<_> = self
            .plan
            .members
            .iter()
            .filter(|member| remaining.len() < 2 || member.window == window)
            .cloned()
            .collect();
        self.plan.restore_members(&restoring)?;
        if self.saved
            && let Err(error) = projects::remove_member(directory, id, window)
        {
            let live: Vec<_> = restoring
                .into_iter()
                .filter(|member| member.window.is_current().unwrap_or(false))
                .collect();
            if let Err(rollback) =
                Self::apply_members(&mut self.recovery, &self.plan.group_app_id, &live)
            {
                return Err(error.context(format!("Taskbar rollback was incomplete: {rollback:#}")));
            }
            return Err(error);
        }
        Ok(remaining)
    }

    fn add_members(
        &mut self,
        additions: Vec<Member>,
        remember: Option<(&Path, Uuid)>,
    ) -> Result<()> {
        let mut next = RecoveryPlan {
            group_app_id: self.plan.group_app_id.clone(),
            members: self
                .plan
                .members
                .iter()
                .filter(|member| member.window.is_current().unwrap_or(true))
                .cloned()
                .collect(),
        };
        let start = next.members.len();
        next.members.extend(additions);
        self.journal.update_members(&next)?;
        let result = Self::apply_members(
            &mut self.recovery,
            &next.group_app_id,
            &next.members[start..],
        )
        .and_then(|()| {
            if let Some((directory, id)) = remember {
                Self::remember_plan(&next, directory, id)?;
            }
            Ok(())
        });
        if let Err(error) = result {
            if let Err(rollback) = next.restore_members(&next.members[start..]) {
                let app_id = next.group_app_id.as_slice();
                // Keep tracking additions that may still use the group ID.
                let mut candidates = next.members.split_off(start);
                candidates.retain(|member| match member.window.is_current() {
                    Ok(false) => false,
                    Ok(true) => member
                        .window
                        .read_app_id()
                        .map_or(true, |value| value.as_deref() == Some(app_id)),
                    Err(_) => true,
                });
                self.plan.members.extend(candidates);
                return Err(error.context(format!("Taskbar rollback was incomplete: {rollback:#}")));
            }
            // The expanded snapshot remains safe: its restore checks the
            // current property before it can touch a rolled-back window.
            return Err(error);
        }
        self.plan = next;
        Ok(())
    }

    fn remember_plan(plan: &RecoveryPlan, directory: &Path, id: Uuid) -> Result<()> {
        let selected = plan.members.iter().map(|member| member.window).collect();
        projects::save_members(directory, id, selected)
            .context("Could not remember the project’s selected windows.")
    }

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
        Self::apply_members(
            &mut self.recovery,
            &self.plan.group_app_id,
            &self.plan.members,
        )
    }

    fn apply_members(
        recovery: &mut RecoveryProcess,
        app_id: &[u16],
        members: &[Member],
    ) -> Result<()> {
        for member in members {
            let window = member.window;
            ensure!(
                recovery.is_running()?,
                "Taskbar crash recovery exited unexpectedly."
            );
            ensure!(
                window.is_current()?
                    && window.is_selectable()
                    && window.read_app_id()? == member.original,
                "A selected window changed before it could be grouped."
            );
            window.write_app_id(Some(app_id))?;
            ensure!(
                window.is_current()? && window.read_app_id()?.as_deref() == Some(app_id),
                "Windows did not retain the project taskbar identity."
            );
        }
        ensure!(
            recovery.is_running()?,
            "Taskbar crash recovery exited unexpectedly."
        );
        Ok(())
    }
}

// Reconcile live state frequently and scan for replacements on a slower cadence.
pub(crate) fn monitor_membership(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick = 0;
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            tick = (tick + 1) % 4;
            let handle = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let state = handle.state::<TaskbarState>();
                state.reconcile();
                if tick == 0
                    && let Ok(directory) = handle.path().app_local_data_dir()
                {
                    let _ = state.reconnect(&directory);
                }
                let _ = wheel::refresh(&handle);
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
        projects
            .into_iter()
            .map(|project| {
                let active = matches!(groups.get(&project.id), Some(Group::Grouped(_)));
                Ok(SavedProject {
                    id: project.id,
                    name: project.name,
                    active,
                    paused: project.paused,
                    ambiguous_window_count: project.ambiguous.len(),
                    // Use the same opaque IDs as the live window list so the UI
                    // can recognize windows that apps hide instead of destroying.
                    assigned_window_ids: project
                        .members
                        .iter()
                        .map(serde_json::to_string)
                        .collect::<serde_json::Result<_>>()?,
                })
            })
            .collect()
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_create_project(app: AppHandle, name: String) -> Result<Uuid, String> {
    run(move || Ok(projects::create(&app.path().app_local_data_dir()?, &name)?.id)).await
}

// Restore any live group before removing the saved project from disk.
#[tauri::command]
pub(crate) async fn taskbar_delete_project(app: AppHandle, project_id: Uuid) -> Result<(), String> {
    run(move || {
        app.state::<TaskbarState>()
            .delete_project(project_id, &app.path().app_local_data_dir()?)
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_apply_group(
    app: AppHandle,
    window_ids: Vec<String>,
    project_id: Option<Uuid>,
) -> Result<Uuid, String> {
    run(move || {
        let windows = window_ids
            .iter()
            .map(|id| serde_json::from_str(id).context("Invalid taskbar window identity."))
            .collect::<Result<Vec<_>>>()?;
        app.state::<TaskbarState>().apply(
            GroupRequest::Select(windows, project_id),
            &app.path().app_local_data_dir()?,
        )
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_restore_group(app: AppHandle, group_id: Uuid) -> Result<(), String> {
    run(move || {
        let directory = app.path().app_local_data_dir()?;
        app.state::<TaskbarState>().restore(
            Some(group_id),
            &directory.join(RECOVERY_DIRECTORY),
            Some(SavedRestore::Pause(&directory)),
        )
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_activate_member(
    app: AppHandle,
    group_id: Uuid,
    window_id: String,
) -> Result<(), String> {
    run(move || {
        let window = serde_json::from_str(&window_id)?;
        app.state::<TaskbarState>()
            .activate_member(group_id, window)
    })
    .await
}

// Resume explicitly so startup restoration can continue to respect saved pauses.
#[tauri::command]
pub(crate) async fn taskbar_resume_project(app: AppHandle, project_id: Uuid) -> Result<(), String> {
    run(move || {
        app.state::<TaskbarState>().apply(
            GroupRequest::Resume(project_id, true),
            &app.path().app_local_data_dir()?,
        )?;
        Ok(())
    })
    .await
}

// Forget the assignment while using the same safe shell restoration path.
#[tauri::command]
pub(crate) async fn taskbar_forget_assignments(
    app: AppHandle,
    project_id: Uuid,
) -> Result<(), String> {
    run(move || {
        let directory = app.path().app_local_data_dir()?;
        app.state::<TaskbarState>().restore(
            Some(project_id),
            &directory.join(RECOVERY_DIRECTORY),
            Some(SavedRestore::Forget(&directory, project_id)),
        )
    })
    .await
}

// Only the workspace can remove members. The wheel can still activate them.
#[tauri::command]
pub(crate) async fn taskbar_remove_member(
    app: AppHandle,
    group_id: Uuid,
    window_id: String,
) -> Result<(), String> {
    run(move || {
        let window = serde_json::from_str(&window_id)?;
        app.state::<TaskbarState>().remove_member(
            group_id,
            window,
            &app.path().app_local_data_dir()?,
        )
    })
    .await
}

#[tauri::command]
pub(crate) async fn taskbar_restore_all(app: AppHandle) -> Result<(), String> {
    run(move || restore_all_with_fallback(&app)).await
}

// Restore exact identities before clearing WITS overrides without a journal.
fn restore_all_with_fallback(app: &AppHandle) -> Result<()> {
    let directory = app.path().app_local_data_dir()?;
    let recovery = directory.join(RECOVERY_DIRECTORY);
    let state = app.state::<TaskbarState>();
    let restored = state.restore(None, &recovery, Some(SavedRestore::Pause(&directory)));
    restored.and(state.reset_missing_identities(&recovery))
}

// A development session or process-tree shutdown may stop both the writer
// and its helper. Retry the durable records on launch without blocking the
// window or restoring any group whose writer still holds its journal lock.
pub(crate) fn recover_on_startup(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| {
            let directory = app.path().app_local_data_dir()?;
            let recovery_directory = directory.join(RECOVERY_DIRECTORY);
            let state = app.state::<TaskbarState>();
            native::with_com(|| recovery::restore_orphans(&recovery_directory))?;
            let mut first_error = state.reset_missing_identities(&recovery_directory).err();
            let remembered: Vec<_> = projects::load(&directory)?
                .into_iter()
                .filter(|project| !project.paused && !project.members.is_empty())
                .collect();
            if !remembered.is_empty() {
                // A previous instance or its recovery worker can still be
                // exiting when the user launches WITS again.
                for _ in 0..12 {
                    if !native::has_other_wits_process()? {
                        for project in remembered {
                            if let Err(error) =
                                state.apply(GroupRequest::Resume(project.id, false), &directory)
                            {
                                first_error.get_or_insert(error.context(format!(
                                    "Could not reopen taskbar project “{}”.",
                                    project.name
                                )));
                            }
                        }
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
            first_error.map_or(Ok(()), Err)
        })();
        // The monitor can retry after startup even when the earlier writer outlasts
        // the initial recovery window.
        app.state::<TaskbarState>()
            .startup_finished
            .store(true, Ordering::Release);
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
