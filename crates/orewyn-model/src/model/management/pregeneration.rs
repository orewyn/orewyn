//! The pre-generation calls of the management protocol.

use serde::{Deserialize, Serialize};

/// What a client asks of the pre-generation runs. Every call answers with the runs after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PregenerationCall {
    /// Only list them.
    List,
    /// A new run of a world.
    Start {
        /// The ID of the world.
        world: String,
        /// The chunks that it covers.
        area: PregenerationArea,
    },
    /// Pauses the run of a world.
    Pause(String),
    /// Resumes it.
    Resume(String),
    /// Cancels it.
    Cancel(String),
}

/// What a client names as the area of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PregenerationArea {
    /// The square around the spawn that reaches this many blocks.
    AroundSpawn(u32),
    /// The square around a column.
    Around {
        /// Its x.
        x: i32,
        /// Its z.
        z: i32,
        /// How many blocks the square reaches.
        radius: u32,
    },
    /// What the world border holds.
    Border,
}
