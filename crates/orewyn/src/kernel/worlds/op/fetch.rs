//! What a plugin reads of chunks that need not be loaded.

/// One `fetch`: what to read, and the copy that gets the answer.
#[derive(Debug)]
pub struct Fetch {
    /// The world to read.
    pub world: String,
    /// The chunk positions, as (x, z).
    pub columns: Vec<[i32; 2]>,
    /// The plugin of the copy that asked.
    pub plugin: String,
    /// Its world; empty at instance scope.
    pub from: String,
    /// Its region key; 0 below region scope.
    pub region: u64,
    /// The number of the request.
    pub ticket: u64,
}
