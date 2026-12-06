//! Persists taskbar projects, live identities, and evidence for recognizing replacement windows.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::native::{self, WindowIdentity, WindowSelector};

const PROJECTS_FILE: &str = "taskbar-projects.json";

#[derive(Deserialize, Serialize)]
pub(super) struct Project {
    pub(super) id: Uuid,
    pub(super) name: String,
    // Existing projects resume automatically until the user pauses them.
    #[serde(default)]
    pub(super) paused: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) members: Vec<WindowIdentity>,
    // Old files contain only exact identities. Learn rules from still-live windows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    selectors: Vec<(WindowIdentity, WindowSelector)>,
    // Ambiguity stays pending even when one of the candidates later closes.
    #[serde(default, skip_serializing_if = "HashSet::is_empty")]
    pub(super) ambiguous: HashSet<WindowIdentity>,
}

// A missing file means there are no saved projects yet. Propagate corrupt or
// inaccessible storage so a failed read cannot overwrite the user's projects.
pub(super) fn load(directory: &Path) -> Result<Vec<Project>> {
    match fs::read(directory.join(PROJECTS_FILE)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).context("Invalid taskbar project data.")?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

// Lock the read–modify–write across app instances and replace the complete
// file only after the updated project list has been written successfully.
pub(super) fn create(directory: &Path, name: &str) -> Result<Project> {
    let name = name.trim();
    ensure!(
        !name.is_empty()
            && name.encode_utf16().count() <= 80
            && !name.chars().any(char::is_control),
        "invalid_project_name"
    );
    let _lock = lock(directory)?;
    let mut projects = load(directory)?;
    let folded_name = name.to_lowercase();
    ensure!(
        projects
            .iter()
            .all(|project| project.name.to_lowercase() != folded_name),
        "duplicate_project_name"
    );

    projects.push(Project {
        id: Uuid::new_v4(),
        name: name.to_owned(),
        paused: false,
        members: Vec::new(),
        selectors: Vec::new(),
        ambiguous: HashSet::new(),
    });
    save(directory, &projects)?;
    projects.pop().context("The new project was not saved.")
}

// Remove only the target entry and make a retry after a completed delete safe.
pub(super) fn delete(directory: &Path, id: Uuid) -> Result<()> {
    let _lock = lock(directory)?;
    let mut projects = load(directory)?;
    let previous_count = projects.len();
    projects.retain(|project| project.id != id);
    if projects.len() != previous_count {
        save(directory, &projects)?;
    }
    Ok(())
}

pub(super) fn save_members(directory: &Path, id: Uuid, members: Vec<WindowIdentity>) -> Result<()> {
    let _lock = lock(directory)?;
    let mut projects = load(directory)?;
    let index = projects
        .iter()
        .position(|project| project.id == id)
        .context("The selected taskbar project no longer exists.")?;
    // Adding live windows must preserve assignments whose windows haven't returned.
    let mut target = projects.remove(index);
    for project in &mut projects {
        project.members.retain(|window| !members.contains(window));
        project
            .selectors
            .retain(|(window, _)| !members.contains(window));
        project.ambiguous.retain(|window| !members.contains(window));
    }
    for window in members {
        // A deliberate selection can resolve exactly one stale matching slot.
        let selector = window.selector();
        if let Some(rule) = &selector {
            let mut pending = target.selectors.iter().filter(|(old, saved)| {
                saved == rule && *old != window && old.is_current().ok() == Some(false)
            });
            if let Some((old, _)) = pending.next()
                && pending.next().is_none()
            {
                let old = *old;
                target.members.retain(|member| *member != old);
                target.selectors.retain(|(member, _)| *member != old);
                target.ambiguous.remove(&old);
            }
        }
        if !target.members.contains(&window) {
            target.members.push(window);
        }
        if !target.selectors.iter().any(|(known, _)| *known == window)
            && let Some(selector) = selector
        {
            target.selectors.push((window, selector));
        }
    }
    projects.insert(index, target);
    save(directory, &projects)
}

// Refresh exact identities only when one saved rule has one unclaimed match.
// A live but hidden window keeps its assignment and is never replaced here.
pub(super) fn refresh_members(directory: &Path) -> Result<Vec<Project>> {
    let _lock = lock(directory)?;
    let mut projects = load(directory)?;
    let mut changed = false;
    let mut reserved = HashSet::new();
    let mut stale = HashSet::new();
    for project in &mut projects {
        for &window in &project.members {
            if window.is_current().ok() == Some(false) {
                if !project.paused {
                    stale.insert(window);
                }
                continue;
            }
            reserved.insert(window);
            if !project.selectors.iter().any(|(known, _)| *known == window)
                && let Some(selector) = window.selector()
            {
                project.selectors.push((window, selector));
                changed = true;
            }
        }
    }
    let mut claims = HashMap::new();
    for project in &projects {
        for (_, selector) in &project.selectors {
            *claims.entry(selector.clone()).or_insert(0usize) += 1;
        }
    }
    let needed: HashSet<_> = projects
        .iter()
        .filter(|project| !project.paused)
        .flat_map(|project| {
            project
                .selectors
                .iter()
                .filter(|(window, _)| !project.ambiguous.contains(window))
        })
        .filter(|(window, rule)| stale.contains(window) && claims.get(rule) == Some(&1))
        .map(|(_, rule)| rule.clone())
        .collect();
    if !needed.is_empty() {
        let mut candidates: HashMap<_, Option<_>> = HashMap::new();
        for (window, _) in native::list()? {
            if let Some(selector) = window.selector()
                && needed.contains(&selector)
            {
                // Count occupied and elevated matches too. They still make
                // the saved rule ambiguous even if WITS cannot assign them.
                candidates
                    .entry(selector)
                    .and_modify(|entry| *entry = None)
                    .or_insert(Some(window));
            }
        }
        for project in projects.iter_mut().filter(|project| !project.paused) {
            for (old, selector) in &mut project.selectors {
                if stale.contains(old) && candidates.get(selector) == Some(&None) {
                    changed |= project.ambiguous.insert(*old);
                }
                if stale.contains(old)
                    && !project.ambiguous.contains(old)
                    && let Some(Some(window)) = candidates.get(selector)
                    && !reserved.contains(window)
                    && window.selector().as_ref() == Some(selector)
                    && let Some(member) = project.members.iter_mut().find(|member| **member == *old)
                {
                    *member = *window;
                    *old = *window;
                    reserved.insert(*window);
                    changed = true;
                }
            }
        }
    }
    if changed {
        save(directory, &projects)?;
    }
    Ok(projects)
}

// Forget one exact window while retaining the project's name and other assignments.
pub(super) fn remove_member(directory: &Path, id: Uuid, window: WindowIdentity) -> Result<()> {
    let _lock = lock(directory)?;
    let mut projects = load(directory)?;
    let project = projects
        .iter_mut()
        .find(|project| project.id == id)
        .context("The selected taskbar project no longer exists.")?;
    project.members.retain(|member| *member != window);
    project.selectors.retain(|(member, _)| *member != window);
    project.ambiguous.remove(&window);
    save(directory, &projects)
}

// Pause and resume preserve the saved identity list across process restarts.
pub(super) fn set_paused(directory: &Path, only: Option<Uuid>, paused: bool) -> Result<()> {
    let _lock = lock(directory)?;
    let mut projects = load(directory)?;
    let mut changed = false;
    for project in &mut projects {
        if only.is_none_or(|id| project.id == id)
            && (only.is_some() || !project.members.is_empty())
            && project.paused != paused
        {
            project.paused = paused;
            changed = true;
        }
    }
    if changed {
        save(directory, &projects)?;
    }
    Ok(())
}

// Forget is explicit and leaves the empty project ready for new assignments.
pub(super) fn forget_members(directory: &Path, id: Uuid) -> Result<()> {
    let _lock = lock(directory)?;
    let mut projects = load(directory)?;
    let mut changed = false;
    for project in &mut projects {
        if project.id == id && (!project.members.is_empty() || project.paused) {
            project.members.clear();
            project.selectors.clear();
            project.ambiguous.clear();
            project.paused = false;
            changed = true;
        }
    }
    if changed {
        save(directory, &projects)?;
    }
    Ok(())
}

fn lock(directory: &Path) -> Result<File> {
    fs::create_dir_all(directory)?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("taskbar-projects.lock"))?;
    FileExt::lock_exclusive(&lock)?;
    Ok(lock)
}

fn save(directory: &Path, projects: &[Project]) -> Result<()> {
    let file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file(), projects)?;
    file.as_file().sync_all()?;
    file.persist(directory.join(PROJECTS_FILE))?;
    Ok(())
}

// Verify that legacy assignments survive Pause and Resume until explicitly forgotten.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_assignments_survive_pause_and_resume() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let id = Uuid::new_v4();
        let window = serde_json::json!({
            "handle": 123,
            "process_id": 456,
            "thread_id": 789,
            "process_started": 42,
        });
        let legacy = serde_json::json!([{ "id": id, "name": "Work", "members": [window] }]);
        fs::write(
            directory.path().join(PROJECTS_FILE),
            serde_json::to_vec(&legacy)?,
        )?;
        let original = load(directory.path())?.remove(0);
        assert!(!original.paused);

        set_paused(directory.path(), None, true)?;
        let paused = load(directory.path())?.remove(0);
        assert!(paused.paused);
        assert_eq!(paused.members, original.members);

        set_paused(directory.path(), Some(id), false)?;
        let resumed = load(directory.path())?.remove(0);
        assert!(!resumed.paused);
        assert_eq!(resumed.members, original.members);

        set_paused(directory.path(), Some(id), true)?;
        forget_members(directory.path(), id)?;
        let forgotten = load(directory.path())?.remove(0);
        assert_eq!(forgotten.id, id);
        assert!(!forgotten.paused);
        assert!(forgotten.members.is_empty());
        Ok(())
    }
}
