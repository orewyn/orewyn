//! The bounds of the database use of an instance.

use std::time::Duration;

/// What bounds the database use of an instance.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Connections for each schema.
    pub connections: u32,
    /// The longest one batch may take. Migrations may take ten times as long.
    pub timeout: Duration,
    /// The most rows in one reply.
    pub rows: usize,
    /// The most bytes of values in one reply.
    pub bytes: usize,
    /// The most requests of one plugin that can wait.
    pub waiting: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 8,
            timeout: Duration::from_secs(10),
            rows: 10_000,
            bytes: 4 * 1024 * 1024,
            waiting: 256,
        }
    }
}
