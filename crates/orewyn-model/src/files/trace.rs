//! The steps by which [`write_atomic`](super::write_atomic) put files on disk, so that the
//! test of a writer can tell a synced write from one that a crash can lose. No test can see
//! a sync from outside the process.

use std::cell::RefCell;
use std::path::PathBuf;

/// A step of an atomic write, recorded once it is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The temporary file is on disk.
    SyncFile(PathBuf),
    /// The temporary file took the name of this file.
    Rename(PathBuf),
    /// The names in this folder are on disk.
    SyncFolder(PathBuf),
    /// What was written into this file in place is on disk.
    SyncData(PathBuf),
}

thread_local! {
    static STEPS: RefCell<Vec<Step>> = const { RefCell::new(Vec::new()) };
}

/// Records a step that a writer outside this crate has done.
pub fn record(step: Step) {
    STEPS.with_borrow_mut(|steps| steps.push(step));
}

/// The steps that this thread has done since the last call.
#[must_use]
pub fn take() -> Vec<Step> {
    STEPS.take()
}
