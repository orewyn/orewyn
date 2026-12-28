//! What a plugin reads of chunks that need not be loaded, and does with points of interest.

use orewyn_shared::world::poi::PoiType;
use uuid::Uuid;

/// What a plugin asks about points of interest.
#[derive(Debug)]
pub enum PointsOp {
    /// `host:blocks/read.find-points`.
    Find(FindPoints),
    /// `host:blocks/write.claim-point`.
    Claim {
        /// Which point, for which mob.
        hold: PointHold,
        /// The plugin that asked.
        plugin: String,
        /// The number of the request.
        ticket: u64,
    },
    /// `host:blocks/write.release-point`.
    Release(PointHold),
}

/// A mob and a point of its world.
#[derive(Debug)]
pub struct PointHold {
    /// The world of both.
    pub world: String,
    /// The mob.
    pub mob: Uuid,
    /// The block of the point.
    pub pos: [i32; 3],
}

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
