//! Saves project names and stable IDs independently of live Windows handles.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const PROJECTS_FILE: &str = "taskbar-projects.json";

#[derive(Deserialize, Serialize)]
pub(super) struct Project {
    pub(super) id: Uuid,
    pub(super) name: String,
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
    fs::create_dir_all(directory)?;
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("taskbar-projects.lock"))?;
    FileExt::lock_exclusive(&lock)?;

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
    });
    let file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer(file.as_file(), &projects)?;
    file.as_file().sync_all()?;
    file.persist(directory.join(PROJECTS_FILE))?;
    projects.pop().context("The new project was not saved.")
}
