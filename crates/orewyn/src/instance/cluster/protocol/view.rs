//! What a proxy's edge needs to know about a game instance
//! ([ADR-0293](../../../../../../docs/adr/ADR-0293-the-client-view-in-the-proxy.md)).

use serde::{Deserialize, Serialize};

use crate::model::{Spawns, WorldInfo, WorldSet};

/// A game instance as its proxy's edge shows it. The registries, blocks and items
/// are not here: the proxy reads them from its own copy of the vanilla data.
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
}

/// One persistent world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewedWorld {
    /// The world ID, `namespace:name`.
    pub id: String,
    /// Where a player appears now.
    pub spawn: (f64, f64, f64),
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
}

impl ViewSource {
    /// The view now: `setworldspawn` moves spawn points.
    pub(crate) fn now(&self) -> GameView {
        let worlds = self.worlds.worlds.iter().map(|world| {
            let WorldInfo { id, spawn } = self.spawns.apply(world);
            let dimension = self.dimensions.get(&id);
            ViewedWorld {
                dimension: dimension
                    .map_or("minecraft:overworld", String::as_str)
                    .to_owned(),
                id,
                spawn,
            }
        });
        GameView {
            minecraft: crate::version::PROTOCOL_VERSION,
            default_world: self.worlds.default.clone(),
            worlds: worlds.collect(),
            view_distance: self.view_distance,
            simulation_distance: self.simulation_distance,
        }
    }
}
