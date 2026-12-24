//! Where lightning strikes in the ticking chunks of a stormy world, as vanilla's
//! `ServerLevel.tickThunder`.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::game_rules::SPAWN_MOBS;
use orewyn_shared::world::spawning::SpawnView as _;

use super::SALT;
use super::bolt::block_at;
use crate::kernel::entities::living_size;
use crate::kernel::tick::State;
use crate::vanilla::rules::BlockPos;
use crate::vanilla::rules::weather::{
    effective_difficulty, is_lightning_tick, lightning_target, skeleton_trap,
};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// How far around the column, and above it, mobs that see the sky draw a strike.
const MOB_RANGE: f64 = 3.0;

impl State {
    /// Lets lightning strike in some of the `ticking` chunks of a thundering world.
    pub(crate) fn strike_lightning(&mut self, world: &str, ticking: &BTreeSet<ChunkPos>) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let (seed, now) = (chunks.seed().cast_unsigned(), chunks.now().cast_unsigned());
        let levels = chunks.weather_levels();
        for &chunk in ticking {
            let at = |v: i32| i64::from(v).cast_unsigned();
            let mixed = seed ^ SALT ^ (at(chunk.x) << 40) ^ (at(chunk.z) << 20) ^ now;
            let mut random = LegacyRandom::new(mixed.cast_signed());
            if !is_lightning_tick(&levels, &mut random) {
                continue;
            }
            let x = (chunk.x << 4) + random.next_int_bounded(16);
            let z = (chunk.z << 4) + random.next_int_bounded(16);
            self.strike_column(world, x, z, &mut random);
        }
    }

    /// A strike that the storm aims at the column of `x` and `z`.
    pub(crate) fn strike_column(&mut self, world: &str, x: i32, z: i32, random: &mut LegacyRandom) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(top) = chunks.motion_surface(x, z) else {
            return;
        };
        let surface = BlockPos::new(x, top, z);
        let rod = chunks.lightning_rod([x, top, z]);
        let exposed = self.exposed(world, [x, top, z]);
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let rod = rod.map(|[x, y, z]| BlockPos::new(x, y, z));
        let target = lightning_target(surface, rod, &exposed, chunks.min_y(), random);
        let pos = [target.x, target.y, target.z];
        if !chunks.rains_at(pos) {
            return;
        }
        let below = chunks.state([pos[0], pos[1] - 1, pos[2]]);
        let on_rod = below
            .and_then(|s| chunks.registry()?.block_name(s))
            .is_some_and(|n| n.ends_with("lightning_rod"));
        let spawn_mobs = self.rules_of(world).bool(SPAWN_MOBS);
        let difficulty = self.difficulty_of(world);
        let day = self.worlds.day_time(world);
        let difficulty = effective_difficulty(difficulty as u8, day);
        let trap = skeleton_trap(spawn_mobs, difficulty, on_rod, random);
        let [x, y, z] = pos.map(f64::from);
        if trap {
            self.set_trap(world, [x, y, z]);
        }
        self.summon_lightning(world, [x + 0.5, y, z + 0.5], trap);
    }

    /// Where the players and mobs that see the sky by the column stand.
    fn exposed(&self, world: &str, [x, y, z]: Pos) -> Vec<BlockPos> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let near =
            |v: f64, c: i32| v >= f64::from(c) - MOB_RANGE && v <= f64::from(c + 1) + MOB_RANGE;
        let players = self
            .players
            .values()
            .filter(|&&p| self.player_box(world, p).is_some())
            .filter_map(|p| Some(self.parts.positions.get(p)?.block()));
        let mobs = self
            .entities
            .all
            .values()
            .filter(|e| e.world == world)
            .filter(|e| e.kind.info().is_some_and(|k| living_size(k.name).is_some()))
            .map(|e| e.position);
        players
            .chain(mobs)
            .filter(|p| near(p[0], x) && near(p[2], z) && p[1] >= f64::from(y) - MOB_RANGE)
            .map(block_at)
            .filter(|&p| chunks.light(p).is_none_or(|(sky, _)| sky >= 15))
            .map(|[x, y, z]| BlockPos::new(x, y, z))
            .collect()
    }
}
