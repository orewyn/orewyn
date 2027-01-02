//! Lying in a bed, which a plugin puts a player into, and the respawn point.

use crate::kernel::blocks::sweeps::{Mover, forget};
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::model::Deed;
use crate::model::RespawnPoint;

use super::Asleep;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How high a sleeper lies above the floor of the bed's block.
const LYING: f64 = 0.6875;
/// A bed of straw keeps no respawn point and falls apart when its sleeper gets up.
pub(super) const STRAW: &str = "minecraft:straw_bed";

impl State {
    /// Keeps a respawn point, and says so when it is another than before.
    pub(super) fn set_respawn_point(&mut self, player: EntityId, point: RespawnPoint) {
        let same = self.rest.is_point(player, &point);
        let anchor =
            self.name_of_block(&point.dimension, point.pos) == Some("minecraft:respawn_anchor");
        let (world, pos) = (point.dimension.clone(), point.pos);
        self.rest.points.insert(player, point);
        if !same {
            if anchor {
                self.sound_of_anchor(&world, pos, "set_spawn");
            }
            self.tell_line(player, "block.minecraft.set_spawn", &[], false);
        }
    }

    /// The head of the bed that has a half at `pos`, and the way it faces.
    pub(super) fn bed_head(&self, world: &str, pos: Pos) -> Option<(Pos, Side)> {
        let facing = self.facing_at(world, pos)?;
        let head = match self.property(world, pos, "part") {
            Some("foot") => facing.from(pos),
            _ => pos,
        };
        Some((head, facing))
    }

    pub(super) fn sleep(&mut self, player: EntityId, world: &str, head: Pos) {
        let facing = self.facing_at(world, head).unwrap_or(Side::North);
        let asleep = Asleep {
            world: world.to_owned(),
            bed: head,
            health: self.fighter(player).living.health,
            facing,
        };
        self.rest.asleep.insert(player, asleep);
        self.set_occupied(world, head, true);
        self.body(player).stance.sleeping = Some(head);
        self.resend_stance(player);
        if let Some(old) = self.activity.positions.get(&player).copied() {
            self.set_position(player, old.moved(Some(lying(head)), None));
            forget(self.chunks.values_mut(), Mover::Entity(player));
        }
        if let Some(statistics) = self.statistics.get(&player) {
            statistics.lock().reset(
                crate::model::statistics::StatType::Custom,
                "minecraft:time_since_rest",
            );
        }
        let straw = self.name_of_block(world, head) == Some(STRAW);
        let slept = if straw {
            "sleep_in_straw_bed"
        } else {
            "sleep_in_bed"
        };
        self.interacted(player, slept);
        self.deed(player, || Deed::SleptInBed);
    }
}

/// Where a sleeper lies in the bed whose head is at `head`.
pub(super) fn lying(head: Pos) -> [f64; 3] {
    let [x, y, z] = head.map(f64::from);
    [x + 0.5, y + LYING, z + 0.5]
}

/// Vanilla's reach of a bed: three blocks across and two up or down.
pub(super) fn in_reach(at: [f64; 3], bed: Pos) -> bool {
    let [x, y, z] = bed.map(f64::from);
    (at[0] - x - 0.5).abs() <= 3.0 && (at[1] - y).abs() <= 2.0 && (at[2] - z - 0.5).abs() <= 3.0
}
