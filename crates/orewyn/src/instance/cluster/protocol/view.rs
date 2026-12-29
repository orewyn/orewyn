//! What a proxy's edge needs to know about a game instance
//! ([ADR-0293](../../../../../../docs/adr/ADR-0293-the-client-view-in-the-proxy.md)).

use serde::{Deserialize, Serialize};

use crate::model::{Spawns, Tag, WorldInfo, WorldSet};

/// A game instance as its proxy's edge shows it. The registries, blocks and items
/// are not here: the proxy reads them from its own copy of the vanilla data. The
/// tags are, because the data packs of the game instance's world change them
/// ([ADR-0826](../../../../../../docs/adr/ADR-0826-a-game-instance-sends-its-tags-to-the-proxy.md)).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameView {
    /// The protocol version of the client that the game instance serves.
    pub minecraft: i32,
    /// The world that players join.
    pub default_world: String,
    /// The persistent worlds.
    pub worlds: Vec<ViewedWorld>,
    /// The chunks around a player that the client sees.
    pub view_distance: u32,
    /// The chunks around a player that the client simulates.
    pub simulation_distance: u32,
    /// Each registry with the tags that clients are sent. A game instance of an
    /// older release sends none, and the proxy then sends vanilla's.
    #[serde(default)]
    pub tags: Vec<(String, Vec<Tag>)>,
}

/// One persistent world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewedWorld {
    /// The world ID, `namespace:name`.
    pub id: String,
    /// Where a player appears now.
    pub spawn: (f64, f64, f64),
    /// Where a player looks there: yaw and pitch.
    #[serde(default)]
    pub rotation: [f32; 2],
    /// The dimension type.
    pub dimension: String,
}

/// Where a game instance reads its view from.
#[derive(Debug, Clone)]
pub(crate) struct ViewSource {
    pub(crate) worlds: WorldSet,
    pub(crate) dimensions: std::collections::BTreeMap<String, String>,
    pub(crate) spawns: Spawns,
    pub(crate) view_distance: u32,
    pub(crate) simulation_distance: u32,
    pub(crate) tags: Vec<(String, Vec<Tag>)>,
}

impl ViewSource {
    /// The view now: `setworldspawn` moves spawn points.
    pub(crate) fn now(&self) -> GameView {
        let worlds = self.worlds.worlds.iter().map(|world| {
            let WorldInfo {
                id,
                spawn,
                rotation,
            } = self.spawns.apply(world);
            let dimension = self.dimensions.get(&id);
            ViewedWorld {
                dimension: dimension
                    .map_or("minecraft:overworld", String::as_str)
                    .to_owned(),
                id,
                spawn,
                rotation,
            }
        });
        GameView {
            minecraft: crate::version::PROTOCOL_VERSION,
            default_world: self.worlds.default.clone(),
            worlds: worlds.collect(),
            view_distance: self.view_distance,
            simulation_distance: self.simulation_distance,
            tags: self.tags.clone(),
        }
    }
}
