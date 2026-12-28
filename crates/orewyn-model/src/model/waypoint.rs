//! What the locator bar shows: waypoints, their icons and their changes.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The style of an icon that nobody changed.
pub const DEFAULT_WAYPOINT_STYLE: &str = "minecraft:default";

/// How a waypoint is drawn. `/waypoint modify` changes it, and player data keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaypointIcon {
    /// A key in the client's waypoint style assets.
    pub style: String,
    /// `0xRRGGBB`; without one the client picks a colour from the UUID.
    pub color: Option<u32>,
}

impl Default for WaypointIcon {
    fn default() -> Self {
        Self {
            style: DEFAULT_WAYPOINT_STYLE.to_owned(),
            color: None,
        }
    }
}

impl WaypointIcon {
    /// A style as typed, `namespace:path` or a bare path, in full; `None` if it is no ID.
    #[must_use]
    pub fn style_id(word: &str) -> Option<String> {
        let (namespace, path) = word.split_once(':').unwrap_or(("", word));
        let namespace = if namespace.is_empty() {
            "minecraft"
        } else {
            namespace
        };
        let fits = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.');
        let valid = namespace.bytes().all(fits) && path.bytes().all(|b| fits(b) || b == b'/');
        valid.then(|| format!("{namespace}:{path}"))
    }
}

/// A player's waypoint as plugins read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerWaypoint {
    /// Whether the player is on the locator bar: not while crouching or with a head covered.
    pub transmits: bool,
    /// How it is drawn.
    pub icon: WaypointIcon,
}

impl Default for PlayerWaypoint {
    fn default() -> Self {
        Self {
            transmits: true,
            icon: WaypointIcon::default(),
        }
    }
}

/// Where a waypoint points. The farther the source, the less a client is told.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum WaypointTarget {
    /// Nowhere: the target of a removal.
    Empty,
    /// The source's block, while the client has its chunk.
    Block([i32; 3]),
    /// The source's chunk, beyond the client's view.
    Chunk([i32; 2]),
    /// The direction to the source in radians, when it is very far.
    Azimuth(f32),
}

/// What happens to a waypoint on a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WaypointOp {
    /// Start showing it, or replace it.
    Track,
    /// Stop showing it.
    Untrack,
    /// Move it.
    Update,
}

/// One change of a client's locator bar.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WaypointChange {
    /// What happens.
    pub op: WaypointOp,
    /// The player that the waypoint shows.
    pub uuid: Uuid,
    /// How it is drawn.
    pub icon: WaypointIcon,
    /// Where it points.
    pub target: WaypointTarget,
}
