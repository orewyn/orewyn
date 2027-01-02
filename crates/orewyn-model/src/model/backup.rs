//! What the kernel needs to back up the worlds: where the copies go.

use std::fmt::Debug;
use std::sync::Arc;

/// A copy that runs beside the ticks.
pub trait Copying: Debug + Send {
    /// Lets the copy read the chunk files: storage has every chunk of its start. Until
    /// then it copies no file of a folder.
    fn release(&mut self);

    /// Whether the copy has ended.
    fn is_done(&self) -> bool;

    /// Waits for the end and returns the name of the new backup. A copy that was not
    /// released ends and leaves nothing.
    ///
    /// # Errors
    ///
    /// A file cannot be read or written.
    fn wait(self: Box<Self>) -> Result<String, String>;
}

/// The backups of an instance.
pub trait BackupStore: Debug + Send + Sync {
    /// The IDs of the worlds of the config that a backup holds.
    fn worlds(&self) -> Vec<String>;

    /// Whether there is nothing on disk to back up.
    fn is_empty(&self) -> bool;

    /// Ticks between two scheduled backups; 0 makes none.
    fn interval(&self) -> u64;

    /// Starts a new backup beside the ticks: notes what the files that are not chunks
    /// hold now, and copies. The backups that are too old go when the copy is whole.
    ///
    /// # Errors
    ///
    /// The copy cannot be started.
    fn start(self: Arc<Self>) -> Result<Box<dyn Copying>, String>;

    /// The names of the complete backups, the oldest first.
    ///
    /// # Errors
    ///
    /// The backup folder cannot be read.
    fn list(&self) -> Result<Vec<String>, String>;
}
