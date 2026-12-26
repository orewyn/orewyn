//! Lying down in a bed and getting up, as vanilla does it.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::behaviour::{BlockView as _, Pos, Side};

use crate::model::Deed;
use crate::model::{GameMode, RespawnPoint};

use super::Asleep;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How dim the sky must be for sleeping.
const DARK: u8 = 4;
/// How high a sleeper lies above the floor of the bed's block.
const LYING: f64 = 0.6875;
/// A bed of straw keeps no respawn point and falls apart when its sleeper gets up.
pub(super) const STRAW: &str = "minecraft:straw_bed";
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
        // Without `vanilla:sleep` a bed is a block that does nothing.
        if !self.cfg.parts.on(crate::plugin::Part::Sleep) || !self.is_bed(&world, clicked) {
            return false;
        }
        let Some((head, facing)) = self.bed_head(&world, clicked) else {
            return true;
        };
        let dimension = self.chunks.get(&world).map(WorldChunks::dimension);
        if matches!(dimension, Some(d) if d == Dimension::NETHER || d == Dimension::END) {
            self.remove_block(&world, head);
            self.remove_block(&world, facing.opposite().from(head));
            self.blast(&world, head);
            return true;
        }
        if let Err(key) = self.lie_down(player, &world, head) {
            self.tell_line(player, key, &[], true);
        }
        true
    }

    fn lie_down(&mut self, player: EntityId, world: &str, head: Pos) -> Result<(), &'static str> {
        if self.rest.is_asleep(player) || self.deaths.is_dead(player) {
            return Ok(());
        }
        self.may_lie(player, world, head)?;
        let yaw = self.activity.positions.get(&player).map_or(0.0, |p| p.yaw);
        if self.name_of_block(world, head) != Some(STRAW) {
            let point = RespawnPoint {
                dimension: world.to_owned(),
                pos: head,
                yaw,
                forced: false,
            };
            self.ask_respawn_point(player, point);
        }
        self.may_sleep(player, world, head)?;
        self.ask_sleep(player, world, head);
        Ok(())
    }

    /// Whether the player reaches the bed and finds it free.
    pub(super) fn may_lie(
        &self,
        player: EntityId,
        world: &str,
        head: Pos,
    ) -> Result<(), &'static str> {
        if self.rest.is_taken(world, head) {
            return Err("block.minecraft.bed.occupied");
        }
        let facing = self.facing_at(world, head).unwrap_or(Side::North);
        let foot = facing.opposite().from(head);
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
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
        Ok(())
    }

    /// Whether it is dark and safe enough to sleep.
    pub(super) fn may_sleep(
        &mut self,
        player: EntityId,
        world: &str,
        head: Pos,
    ) -> Result<(), &'static str> {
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
        Ok(())
    }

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

    /// The head of the bed that has a half at `pos`, and the way it faces.
    pub(super) fn bed_head(&self, world: &str, pos: Pos) -> Option<(Pos, Side)> {
        let facing = self.facing_at(world, pos)?;
        let head = match self.property_at(world, pos, "part").as_deref() {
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
            since: self.tick,
            health: self.fighter(player).living.health,
            facing,
        };
        self.rest.asleep.insert(player, asleep);
        self.set_occupied(world, head, true);
        self.body(player).stance.sleeping = Some(head);
        self.resend_stance(player);
        if let Some(old) = self.activity.positions.get(&player).copied() {
            self.set_position(player, old.moved(Some(lying(head)), None));
        }
        if let Some(statistics) = self.statistics.get(&player) {
            statistics.lock().reset(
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
