//! Falls and what falls on a player.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::physics::Aabb;

use crate::model::{Effect, GameMode};
use orewyn_contracts::BlockHook;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::surroundings::{Cells, floor};

/// Below the feet, where vanilla looks for the block that is landed on.
const ON: f64 = 0.2;

/// How a landing counts a fall.
#[derive(Clone, Copy)]
pub(crate) struct Landing {
    /// The part of the fall that counts.
    pub(crate) shorter: f64,
    /// Blocks on top of the fall.
    pub(crate) extra: f64,
    /// The part of the damage that is taken.
    pub(crate) softer: f32,
    /// The damage type.
    pub(crate) kind: &'static str,
}

const PLAIN: Landing = Landing {
    shorter: 1.0,
    extra: 0.0,
    softer: 1.0,
    kind: "fall",
};

/// A fall on a speleothem.
const STALAGMITE: Landing = Landing {
    extra: 2.5,
    softer: 2.0,
    kind: "stalagmite",
    ..PLAIN
};

impl Cells<'_> {
    /// The name of the block at a point, without `minecraft:`.
    fn block_at(&self, at: [f64; 3]) -> Option<&str> {
        let (_, name) = self.name(at.map(floor))?;
        Some(name.trim_start_matches("minecraft:"))
    }

    /// Whether a fall starts again below the block at `to`, as one in vanilla's
    /// `#fall_damage_resetting`: ladders, vines, cobwebs.
    pub(crate) fn holds_a_fall(
        &self,
        to: [f64; 3],
        block_tags: &BTreeMap<String, BTreeSet<String>>,
    ) -> bool {
        let resetting = block_tags.get("minecraft:fall_damage_resetting");
        let name = self.name(to.map(floor)).map(|(_, name)| name);
        resetting
            .zip(name)
            .is_some_and(|(tag, name)| tag.contains(name))
    }

    /// What the block that is landed on does to the fall.
    pub(crate) fn landing(&self, [x, y, z]: [f64; 3]) -> Landing {
        let below = [x, y - ON, z];
        if self.stalagmite(below) {
            return STALAGMITE;
        }
        match self.block_at(below) {
            Some("hay_block" | "honey_block") => Landing {
                softer: 0.2,
                ..PLAIN
            },
            Some("slime_block") => Landing {
                softer: 0.0,
                ..PLAIN
            },
            Some(bed) if bed.ends_with("_bed") => Landing {
                shorter: 0.5,
                ..PLAIN
            },
            _ => PLAIN,
        }
    }

    /// Whether the block at a point is a tip that points up, of any speleothem.
    fn stalagmite(&self, at: [f64; 3]) -> bool {
        self.chunks.state(at.map(floor)).is_some_and(|state| {
            self.property(state, "vertical_direction") == Some("up")
                && self.property(state, "thickness") == Some("tip")
        })
    }
}

impl State {
    /// Follows one move of a player, and hurts it when it lands after a long fall.
    pub(crate) fn fell(&mut self, player: EntityId, from: [f64; 3], to: [f64; 3], ground: bool) {
        let at = self.in_blocks(player);
        let soft = at.is_some_and(|at| at.water || at.powder_snow);
        let stance = self.body(player).stance;
        let living = self.living(player);
        let floats = living.has(Effect::SlowFalling) || living.has(Effect::Levitation);
        let drop = from[1] - to[1];
        let slid = !ground && drop > 0.0 && self.slid_down(player, to);
        let caught = self
            .cells_of(player)
            .is_some_and(|c| c.holds_a_fall(to, &self.commands.block_tags));
        let held = slid || floats || soft || self.may_fly(player) || caught;
        let tick = self.tick;
        let exposure = self.exposure(player);
        // After its grace time a burst ends where a fall does.
        let spent = exposure.blown_from.is_some_and(|burst| tick > burst.until);
        if held {
            exposure.blown_from = exposure.blown_from.filter(|_| !spent);
            exposure.fallen = 0.0;
            self.fall_ended(player);
            return;
        }
        exposure.fallen += drop.max(0.0);
        // A gentle glide forgets the fall.
        if stance.gliding && drop < 0.5 {
            exposure.fallen = exposure.fallen.min(1.0);
        }
        if at.is_some_and(|at| at.lava) {
            exposure.fallen /= 2.0;
        }
        // Rising starts the fall again.
        if !ground && drop < 0.0 {
            exposure.fallen = 0.0;
            exposure.fall_start = None;
        }
        if drop > 0.0 && exposure.fall_start.is_none() {
            self.fall_started(player, from);
        }
        if !ground {
            return;
        }
        let exposure = self.exposure(player);
        let mut fallen = std::mem::take(&mut exposure.fallen);
        if let Some(burst) = exposure.blown_from {
            fallen = fallen.min((burst.from[1] - to[1]).max(0.0));
        }
        exposure.blown_from = exposure.blown_from.filter(|_| !spent);
        self.trample(player, to, fallen);
        if fallen > 0.0 {
            self.footstep(player, to, BlockHook::FallOn, fallen);
        }
        let landing = self.cells_of(player).map_or(PLAIN, |c| c.landing(to));
        let counted = if fallen > 0.0 {
            fallen * landing.shorter + landing.extra
        } else {
            0.0
        };
        self.count_fall(player, counted);
        let damage = self.fall_damage_of(player, counted, landing.softer);
        if damage > 0.0 {
            self.harm(player, landing.kind, damage);
        }
        // Vanilla tells of no fall that killed.
        if self.living(player).health > 0.0 {
            self.fall_ended(player);
        }
    }

    /// Hurts a player whose mount landed after a fall that counts `fallen` blocks.
    pub(crate) fn fall_on_rider(&mut self, player: EntityId, fallen: f64, landing: Landing) {
        if self.may_fly(player) {
            return;
        }
        self.count_fall(player, fallen);
        let damage = self.fall_damage_of(player, fallen, landing.softer);
        if damage > 0.0 {
            self.harm(player, landing.kind, damage);
        }
    }

    fn may_fly(&self, player: EntityId) -> bool {
        let row = self.worlds.client_of(player);
        row.is_some_and(|row| row.abilities.may_fly)
    }

    /// The blocks that landed with a weight in this tick hurt the players under them.
    pub(super) fn drop_on_players(&mut self) {
        let mut landed = Vec::new();
        for (world, chunks) in &mut self.chunks {
            let struck = std::mem::take(&mut chunks.falls.struck);
            landed.extend(struck.into_iter().map(|s| (world.clone(), s)));
        }
        let mut hits = Vec::new();
        for (world, struck) in landed {
            for &player in self.players.values() {
                let Some(p) = self.activity.positions.get(&player) else {
                    continue;
                };
                let height = self.player_height(player);
                let body = Aabb::of_entity([p.x, p.y, p.z], 0.6, height);
                if self.members.get(&player) == Some(&world) && body.intersects(&struck.at) {
                    hits.push((player, struck.kind, struck.damage));
                }
            }
        }
        for (player, kind, damage) in hits {
            let mode = self.worlds.client_of(player).map(|c| c.mode);
            if mode != Some(GameMode::Spectator) {
                self.harm(player, kind, damage);
            }
        }
    }

    /// A teleport ends a fall.
    pub(crate) fn forget_fall(&mut self, player: EntityId) {
        let exposure = self.exposure(player);
        exposure.fallen = 0.0;
        exposure.fall_start = None;
        exposure.blown_from = None;
    }
}
