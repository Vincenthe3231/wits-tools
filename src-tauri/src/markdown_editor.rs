//! Defines the native Markdown session and the document data returned to Vue.
pub(crate) mod commands;
mod error;
mod files;
mod images;
mod package;
mod recovery;

// Let the Visual document tool reuse the editor's native errors and atomic file writers.
pub(crate) use error::{EditorError, EditorErrorCode, EditorResult};
pub(crate) use files::{write_attachment, write_recovery};

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileVersion {
    path: PathBuf,
    fingerprint: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
/// Carries the file association explicitly so Vue can choose Save or Save As.
pub struct OpenDocument {
    file_backed: bool,
    name: String,
    markdown: String,
    path: Option<PathBuf>,
    modified_at: Option<u64>,
}

// Keep missing file timestamps optional so they never block opening or restoring a document.
pub(crate) fn modified_at(path: &Path) -> Option<u64> {
    let time = std::fs::metadata(path).ok()?.modified().ok()?;
    u64::try_from(time.duration_since(UNIX_EPOCH).ok()?.as_millis()).ok()
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryDraft {
    name: String,
    markdown: String,
    original: Option<FileVersion>,
    #[serde(default)]
    modified_at: Option<u64>,
}

#[derive(Default)]
/// Tracks the file version used to detect an external edit during save.
pub struct EditorState(Mutex<Option<FileVersion>>);
