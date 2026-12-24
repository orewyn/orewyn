//! The counts that cap the cycle: for the world, near each player, and the spawn costs.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::spawning::{Cycle, SpawnView};

use super::Category;
use super::VanillaSpawning;
use crate::vanilla::worldgen::math::java::d2i;

/// A player counts for the chunks whose centre is this near, over the ground.
const NEAR_CHUNK_SQ: f64 = 128.0 * 128.0;

pub(super) struct Tally {
    /// The centre of each player, over the ground.
    players: Vec<[f64; 2]>,
    /// The mobs of each category near each player.
    local: Vec<BTreeMap<&'static str, usize>>,
    global: BTreeMap<&'static str, usize>,
    spawnable: usize,
    /// The spawn costs that the mobs lay down, each with its place.
    charges: Vec<([i32; 3], f64)>,
}

impl Tally {
    pub(super) fn new(spawning: &VanillaSpawning, view: &dyn SpawnView, cycle: &Cycle<'_>) -> Self {
        let players: Vec<[f64; 2]> = cycle.players.iter().map(|p| [p[0], p[2]]).collect();
        let mut tally = Self {
            local: vec![BTreeMap::new(); players.len()],
            players,
            global: BTreeMap::new(),
            spawnable: spawnable_chunks(cycle.players),
            charges: Vec::new(),
        };
        for mob in cycle.mobs {
            let kinds = &spawning.data.kinds;
            let Some(index) = kinds.iter().position(|k| k.name == mob.kind) else {
                continue;
            };
            let Some(category) = mob
                .category
                .or_else(|| kinds.get(index).map(|k| k.category))
            else {
                continue;
            };
            let pos = mob.position.map(|c| d2i(c.floor()));
            if mob.category.is_none() {
                tally.charge(cost(spawning, view, index, pos), pos);
            }
            tally.count(category, ChunkPos::of_block(pos[0], pos[2]));
        }
        tally
    }

    fn near(player: [f64; 2], chunk: ChunkPos) -> bool {
        let dx = f64::from((chunk.x << 4) + 8) - player[0];
        let dz = f64::from((chunk.z << 4) + 8) - player[1];
        dx * dx + dz * dz < NEAR_CHUNK_SQ
    }

    fn count(&mut self, category: Category, chunk: ChunkPos) {
        *self.global.entry(category.name()).or_default() += 1;
        for (player, counts) in self.players.iter().zip(&mut self.local) {
            if Self::near(*player, chunk) {
                *counts.entry(category.name()).or_default() += 1;
            }
        }
    }

    pub(super) fn below_global_cap(&self, category: Category) -> bool {
        let count = self.global.get(category.name()).copied().unwrap_or(0);
        count < VanillaSpawning::cap(category, self.spawnable)
    }

    /// Whether any player near the chunk has room for one more.
    pub(super) fn below_local_cap(&self, category: Category, chunk: ChunkPos) -> bool {
        self.players
            .iter()
            .zip(&self.local)
            .any(|(player, counts)| {
                let count = counts.get(category.name()).copied().unwrap_or(0);
                Self::near(*player, chunk) && count < category.max()
            })
    }

    fn charge(&mut self, cost: Option<(f64, f64)>, pos: [i32; 3]) {
        if let Some((_, charge)) = cost {
            self.charges.push((pos, charge));
        }
    }

    /// Whether a spawn cost, if there is one, fits at `pos`.
    pub(super) fn affords(&self, cost: Option<(f64, f64)>, pos: [i32; 3]) -> bool {
        let Some((budget, charge)) = cost else {
            return true;
        };
        let potential: f64 = self
            .charges
            .iter()
            .map(|&(at, c)| {
                let d: f64 = (0..3)
                    .map(|i| {
                        f64::from(at.get(i).copied().unwrap_or_default())
                            - f64::from(pos.get(i).copied().unwrap_or_default())
                    })
                    .map(|d| d * d)
                    .sum();
                c / d.sqrt()
            })
            .sum();
        potential * charge <= budget
    }

    pub(super) fn add(&mut self, category: Category, cost: Option<(f64, f64)>, feet: [f64; 3]) {
        let pos = feet.map(|c| d2i(c.floor()));
        self.charge(cost, pos);
        self.count(category, ChunkPos::of_block(pos[0], pos[2]));
    }
}

/// The budget and charge of a type in the biome at `pos`.
pub(super) fn cost(
    spawning: &VanillaSpawning,
    view: &dyn SpawnView,
    kind: usize,
    pos: [i32; 3],
) -> Option<(f64, f64)> {
    let biome = view.biome(pos)?;
    let biome = spawning.data.biomes.get(biome as usize)?;
    biome.costs.get(&kind).copied()
}

/// The chunks within eight of any player, which the cap of the world grows with.
fn spawnable_chunks(players: &[[f64; 3]]) -> usize {
    let mut chunks = BTreeSet::new();
    for p in players {
        let at = ChunkPos::of_block(d2i(p[0].floor()), d2i(p[2].floor()));
        for x in at.x - 8..=at.x + 8 {
            chunks.extend((at.z - 8..=at.z + 8).map(|z| (x, z)));
        }
    }
    chunks.len()
}
