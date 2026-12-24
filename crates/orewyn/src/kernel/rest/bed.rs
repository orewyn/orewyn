//! Lying down in a bed and getting up, as vanilla does it.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::{BlockView as _, Pos, Side};

use crate::model::{GameMode, RespawnPoint};

use super::Asleep;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How dim the sky must be for sleeping.
const DARK: u8 = 4;
/// How high a sleeper lies above the floor of the bed's block.
const LYING: f64 = 0.6875;
/// A bed of straw keeps no respawn point and falls apart when its sleeper gets up.
const STRAW: &str = "minecraft:straw_bed";
/// The mobs that keep a survival player awake when near: vanilla's `Monster`s. A zombified
/// piglin only does so when angry, which mobs cannot be yet.
const MONSTERS: &[&str] = &[
    "blaze",
    "bogged",
    "breeze",
    "cave_spider",
    "creaking",
    "creeper",
    "drowned",
    "elder_guardian",
    "enderman",
    "endermite",
    "evoker",
    "giant",
    "guardian",
    "hoglin",
    "husk",
    "illusioner",
    "parched",
    "piglin",
    "piglin_brute",
    "pillager",
    "ravager",
    "silverfish",
    "skeleton",
    "spider",
    "stray",
    "vex",
    "vindicator",
    "warden",
    "witch",
    "wither",
    "wither_skeleton",
    "zoglin",
    "zombie",
    "zombie_villager",
];

impl State {
    /// A click on a bed. Returns whether the block is one.
    pub(crate) fn use_bed(&mut self, player: EntityId, clicked: Pos) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        if !self.is_bed(&world, clicked) {
            return false;
        }
        let Some(facing) = self.facing_at(&world, clicked) else {
            return true;
        };
        let head = match self.property_at(&world, clicked, "part").as_deref() {
            Some("foot") => facing.from(clicked),
            _ => clicked,
        };
        let dimension = self.chunks.get(&world).map(WorldChunks::dimension);
        if matches!(dimension, Some(d) if d == Dimension::NETHER || d == Dimension::END) {
            // ponytail: the bed only vanishes. Upgrade path: the explosion of issue 202.
            self.remove_block(&world, head);
            self.remove_block(&world, facing.opposite().from(head));
            return true;
        }
        if let Err(key) = self.lie_down(player, &world, head, facing) {
            self.tell_line(player, key, &[], true);
        }
        true
    }

    fn lie_down(
        &mut self,
        player: EntityId,
        world: &str,
        head: Pos,
        facing: Side,
    ) -> Result<(), &'static str> {
        if self
            .rest
            .asleep
            .values()
            .any(|a| a.world == world && a.bed == head)
        {
            return Err("block.minecraft.bed.occupied");
        }
        if self.rest.is_asleep(player) || self.deaths.is_dead(player) {
            return Ok(());
        }
        let foot = facing.opposite().from(head);
        let Some(at) = self.parts.positions.get(&player).map(Position::block) else {
            return Ok(());
        };
        if ![head, foot].iter().any(|&b| in_reach(at, b)) {
            return Err("block.minecraft.bed.too_far_away");
        }
        if [head, foot]
            .iter()
            .any(|&b| self.smothers(world, Side::Up.from(b)))
        {
            return Err("block.minecraft.bed.obstructed");
        }
        let yaw = self.parts.positions.get(&player).map_or(0.0, |p| p.yaw);
        if self.name_of_block(world, head) != Some(STRAW) {
            let point = RespawnPoint {
                dimension: world.to_owned(),
                pos: head,
                yaw,
                forced: false,
            };
            self.set_respawn_point(player, point);
        }
        let dark = self
            .chunks
            .get(world)
            .is_some_and(|c| c.sky_darken() >= DARK);
        if !dark {
            return Err("block.minecraft.bed.no_sleep");
        }
        if self.game_mode(player) != GameMode::Creative && self.monsters_near(world, head) {
            return Err("block.minecraft.bed.not_safe");
        }
        self.sleep(player, world, head, facing);
        Ok(())
    }

    /// Keeps a respawn point, and says so when it is another than before.
    pub(super) fn set_respawn_point(&mut self, player: EntityId, point: RespawnPoint) {
        let same = self
            .rest
            .points
            .get(&player)
            .is_some_and(|old| old.dimension == point.dimension && old.pos == point.pos);
        self.rest.points.insert(player, point);
        if !same {
            self.tell_line(player, "block.minecraft.set_spawn", &[], false);
        }
    }

    fn smothers(&self, world: &str, pos: Pos) -> bool {
        self.chunks.get(world).is_some_and(|c| {
            c.state(pos)
                .and_then(|s| c.traits(s))
                .is_some_and(|t| t.full_cube && t.blocks_motion)
        })
    }

    fn monsters_near(&self, world: &str, bed: Pos) -> bool {
        let [x, y, z] = bed.map(f64::from);
        self.entities.all.values().any(|e| {
            let [ex, ey, ez] = e.position;
            e.world == world
                && (ex - x - 0.5).abs() <= 8.0
                && (ey - y).abs() <= 5.0
                && (ez - z - 0.5).abs() <= 8.0
                && e.kind.info().is_some_and(|k| MONSTERS.contains(&k.name))
        })
    }

    fn sleep(&mut self, player: EntityId, world: &str, head: Pos, facing: Side) {
        let asleep = Asleep {
            world: world.to_owned(),
            bed: head,
            since: self.tick,
            health: self.health_of(player),
            facing,
        };
        self.rest.asleep.insert(player, asleep);
        self.set_occupied(world, head, true);
        self.body(player).stance.sleeping = Some(head);
        self.resend_stance(player);
        if let Some(old) = self.parts.positions.get(&player).copied() {
            let [x, y, z] = head.map(f64::from);
            let lying = [x + 0.5, y + LYING, z + 0.5];
            self.set_position(player, old.moved(Some(lying), None));
        }
        if let Some(statistics) = self.statistics.get_mut(&player) {
            statistics.reset(
                crate::model::statistics::StatType::Custom,
                "minecraft:time_since_rest",
            );
        }
        let straw = self.name_of_block(world, head) == Some(STRAW);
        let slept = if straw {
            "minecraft:sleep_in_straw_bed"
        } else {
            "minecraft:sleep_in_bed"
        };
        self.custom(player, slept, 1);
    }

    /// Marks both halves of a bed.
    pub(super) fn set_occupied(&mut self, world: &str, head: Pos, occupied: bool) {
        let Some(facing) = self.facing_at(world, head) else {
            return;
        };
        let value = if occupied { "true" } else { "false" };
        for pos in [head, facing.opposite().from(head)] {
            if self.is_bed(world, pos) {
                self.set_property(world, pos, "occupied", value);
            }
        }
    }

    /// Gets a sleeper up and, if it is still at its bed, puts it beside the bed.
    pub(crate) fn leave_bed(&mut self, player: EntityId) {
        let Some(asleep) = self.rest.asleep.remove(&player) else {
            return;
        };
        self.set_occupied(&asleep.world, asleep.bed, false);
        let straw = self.name_of_block(&asleep.world, asleep.bed) == Some(STRAW);
        self.body(player).stance.sleeping = None;
        self.resend_stance(player);
        let at = self.parts.positions.get(&player).copied();
        let here = self.members.get(&player) == Some(&asleep.world)
            && at.is_some_and(|p| in_reach(p.block(), asleep.bed));
        if here && !self.deaths.is_dead(player) {
            let position = self.beside(&asleep.world, asleep.bed, Some(asleep.facing));
            let rotation = at.map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
            let op = crate::kernel::worlds::ClientOp::Teleport { position, rotation };
            self.apply_client(player, op);
        }
        if straw {
            let foot = asleep.facing.opposite().from(asleep.bed);
            self.remove_block(&asleep.world, asleep.bed);
            self.remove_block(&asleep.world, foot);
        }
    }
}

/// Vanilla's reach of a bed: three blocks across and two up or down.
fn in_reach(at: [f64; 3], bed: Pos) -> bool {
    let [x, y, z] = bed.map(f64::from);
    (at[0] - x - 0.5).abs() <= 3.0 && (at[1] - y).abs() <= 2.0 && (at[2] - z - 0.5).abs() <= 3.0
}
