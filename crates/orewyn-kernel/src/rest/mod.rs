//! Beds, respawn anchors, sleeping and the phantoms that come to those who do not rest
//! ([ADR-0289](../../../../docs/adr/ADR-0289-sleep-beds-and-respawn-points.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::sleep::Sleepers;

use crate::model::{Message, PlayerCommand, RespawnPoint};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod anchor;
mod ask;
mod bed;
mod blocks;
mod night;
mod phantom;
mod plugin;
pub use plugin::RestChange;
mod point;
mod split;
pub(crate) use point::Spot;
mod wake;

/// What is kept about sleeping and respawn points.
#[derive(Debug, Default)]
pub(crate) struct Rest {
    /// Who lies in a bed.
    asleep: BTreeMap<EntityId, Asleep>,
    /// Where each player respawns, if not at the world's spawn.
    points: BTreeMap<EntityId, RespawnPoint>,
    /// The sleepers that each world's players were last told of.
    told: BTreeMap<String, Sleepers>,
    /// Dead players whose respawn waits for a chunk, and the tick to stop waiting.
    waiting: BTreeMap<EntityId, u64>,
    /// The players that are being placed around the world spawn.
    pub(crate) spread: crate::kernel::spread::Spread,
    /// The tick of the next phantom spawn of each world.
    phantoms: BTreeMap<String, u64>,
    /// What waits for the plugins.
    asked: Vec<ask::Asked>,
}

/// A player in a bed.
#[derive(Debug, Clone)]
struct Asleep {
    world: String,
    /// The head of the bed.
    bed: Pos,
    /// The tick at which it lay down.
    since: u64,
    /// Its health in the last tick: less of it wakes the player.
    health: f32,
    /// The bed's facing, to find where to stand up.
    facing: orewyn_shared::world::behaviour::Side,
}

impl Rest {
    pub(crate) fn respawn_point(&self, player: EntityId) -> Option<&RespawnPoint> {
        self.points.get(&player)
    }

    pub(crate) fn restore_point(&mut self, player: EntityId, point: Option<RespawnPoint>) {
        match point {
            Some(point) => self.points.insert(player, point),
            None => self.points.remove(&player),
        };
    }

    /// Whether `point` is the player's respawn point already, whatever way it faces.
    fn is_point(&self, player: EntityId, point: &RespawnPoint) -> bool {
        self.points
            .get(&player)
            .is_some_and(|old| old.dimension == point.dimension && old.pos == point.pos)
    }

    fn is_taken(&self, world: &str, head: Pos) -> bool {
        self.asleep
            .values()
            .any(|a| a.world == world && a.bed == head)
    }

    pub(crate) fn is_asleep(&self, player: EntityId) -> bool {
        self.asleep.contains_key(&player)
    }

    /// The players whose respawn waits.
    fn waiting(&self) -> BTreeSet<EntityId> {
        self.waiting.keys().copied().collect()
    }
}

impl State {
    /// One tick of sleeping, waiting respawns and phantoms.
    pub(crate) fn tick_rest(&mut self) {
        for player in self.rest.waiting() {
            self.respawn(player);
        }
        self.tick_sleep();
        if !self.ticking.stands() {
            self.spawn_phantoms();
        }
    }

    /// Gets a player who leaves out of its bed and forgets it.
    pub(crate) fn forget_rest(&mut self, player: EntityId) {
        self.leave_bed(player);
        self.rest.points.remove(&player);
        self.rest.waiting.remove(&player);
        self.rest.asked.retain(|a| a.player != player);
    }

    /// A respawn point at `pos` that faces as the player does, level, and is not forced.
    fn point_here(&self, player: EntityId, dimension: &str, pos: Pos) -> RespawnPoint {
        RespawnPoint {
            dimension: dimension.to_owned(),
            pos,
            yaw: self.activity.positions.get(&player).map_or(0.0, |p| p.yaw),
            pitch: 0.0,
            forced: false,
        }
    }

    /// Tells a player a line that its client translates.
    fn tell_line(&mut self, player: EntityId, key: &str, args: &[u32], overlay: bool) {
        let message = Message {
            translatable_params: args.iter().map(ToString::to_string).collect(),
            ..Message::key(key)
        };
        let command = PlayerCommand::SystemMessage { message, overlay };
        self.send_command(player, command);
    }
}
