//! Where the values that plugins store on a world are kept
//! ([ADR-0440](../../../../docs/adr/ADR-0440-data-that-a-world-stores.md)).

use std::fmt::Debug;
use std::io;

/// The values of one saved world, as a binary NBT compound; empty when there are none.
pub trait SavedValues: Debug + Send + Sync {
    /// Reads the values.
    ///
    /// # Errors
    ///
    /// Fails if they cannot be read.
    fn read(&self) -> io::Result<Vec<u8>>;

    /// Writes the values.
    ///
    /// # Errors
    ///
    /// Fails if they cannot be written.
    fn write(&self, values: &[u8]) -> io::Result<()>;
}
