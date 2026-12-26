//! What a plugin reads of chunks that need not be loaded.

/// One `fetch`: what to read, and the plugin that gets the answer.
#[derive(Debug)]
pub struct Fetch {
    /// The world to read.
    pub world: String,
    /// The chunk positions, as (x, z).
    pub columns: Vec<[i32; 2]>,
    /// The plugin that asked.
    pub plugin: String,
    /// The number of the request.
    pub ticket: u64,
}
