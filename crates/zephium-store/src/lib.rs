//! Bounded, crash-aware SQLite persistence behind one dedicated actor.

mod actor;
mod bounded_json;
mod essentials;
mod hub;
pub use hub::media::{admit as admit_media, MediaAdmissionError, MediaStore};
pub use hub::profile_avatars::prepare_avatar_photo;
mod legacy;
mod migrations;
mod pane;
mod window_frame;
pub use window_frame::{WindowFrame, WindowMonitor, WindowRect};
#[cfg(target_os = "windows")]
mod windows_file_identity;

pub use actor::SqliteStore;

/// Closed stage of the most recent protected Windows Work storage failure.
/// A stage name only: never a path, profile, or storage error text, so a
/// refused Work admission can name which check failed in diagnostics.
static WINDOWS_WORK_STORAGE_STAGE: std::sync::Mutex<&'static str> = std::sync::Mutex::new("");

/// The stage that most recently refused protected Windows Work storage.
pub fn last_windows_work_storage_stage() -> &'static str {
    *WINDOWS_WORK_STORAGE_STAGE
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

#[cfg_attr(not(all(windows, feature = "work-execution")), allow(dead_code))]
pub(crate) fn mark_windows_work_storage_stage(stage: &'static str) {
    *WINDOWS_WORK_STORAGE_STAGE
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = stage;
}
#[cfg(all(windows, feature = "work-execution"))]
pub use hub::WindowsWorkStorage;

mod work_frames;
mod work_migration_v2;
pub use work_frames::{WorkFrameRecord, WorkFrameStore};
