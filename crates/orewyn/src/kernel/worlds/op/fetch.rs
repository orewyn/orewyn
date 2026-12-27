//! What a plugin reads of chunks that need not be loaded.

use orewyn_shared::world::poi::PoiType;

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

/// One `find-points`: where to search, and the plugin that gets the answer.
#[derive(Debug)]
pub struct FindPoints {
    /// The world to search.
    pub world: String,
    /// The middle of the search.
    pub center: [i32; 3],
    /// How far it reaches on x and z, in blocks.
    pub radius: i32,
    /// The types of point that count.
    pub wanted: Vec<&'static PoiType>,
    /// The plugin that asked.
    pub plugin: String,
    /// The number of the request.
    pub ticket: u64,
}
