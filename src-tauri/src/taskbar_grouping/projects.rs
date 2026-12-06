//! Persists project names and the exact windows selected for each project.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::native::WindowIdentity;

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
    for project in &mut projects {
        project.members.retain(|window| !members.contains(window));
    }
    projects[index].members = members;
    save(directory, &projects)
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
