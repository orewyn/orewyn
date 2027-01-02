//! The counts that cap the cycle: for the world, near each player, and the spawn costs.

use orewyn_shared::world::Vec3;
use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::spawning::{Cycle, SpawnView};

use super::Category;
use super::VanillaSpawning;
use super::place::distance_sq;
use crate::vanilla::worldgen::math::java::d2i;

/// A player counts for the chunks whose centre is this near, over the ground.
const NEAR_CHUNK_SQ: f64 = 128.0 * 128.0;

/// A count of mobs for each category, in the order of [`Category::ALL`].
type Counts = [usize; Category::ALL.len()];

/// What the counts of one cycle fill, kept for the next one so that a cycle in which
/// nothing changes allocates nothing.
#[derive(Default)]
pub(super) struct Tally {
    /// The centre of each player, over the ground.
    players: Vec<[f64; 2]>,
    /// The mobs of each category near each player.
    local: Vec<Counts>,
    global: Counts,
    spawnable: Spawnable,
    /// The spawn costs that the mobs lay down, each with its place.
    charges: Vec<([i32; 3], f64)>,
}

impl Tally {
    /// Counts the mobs of `cycle`, forgetting those of the cycle before.
    pub(super) fn count_all(
        &mut self,
        spawning: &VanillaSpawning,
        view: &dyn SpawnView,
        cycle: &Cycle<'_>,
    ) {
        self.players.clear();
        self.players
            .extend(cycle.players.iter().map(|p| [p.x, p.z]));
        self.local.clear();
        self.local.resize(self.players.len(), Counts::default());
        self.global = Counts::default();
        self.charges.clear();
        self.spawnable.update(cycle.players);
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
            let pos = <[f64; 3]>::from(mob.position).map(|c| d2i(c.floor()));
            if mob.category.is_none() {
                self.charge(cost(spawning, view, index, pos), pos);
            }
            self.count(category, ChunkPos::of_block(pos[0], pos[2]));
        }
    }

    fn near(player: [f64; 2], chunk: ChunkPos) -> bool {
        let dx = f64::from((chunk.x << 4) + 8) - player[0];
        let dz = f64::from((chunk.z << 4) + 8) - player[1];
        dx * dx + dz * dz < NEAR_CHUNK_SQ
    }

    fn count(&mut self, category: Category, chunk: ChunkPos) {
        let slot = slot_of(category);
        if let Some(count) = self.global.get_mut(slot) {
            *count += 1;
        }
        for (player, counts) in self.players.iter().zip(&mut self.local) {
            if Self::near(*player, chunk)
                && let Some(count) = counts.get_mut(slot)
            {
                *count += 1;
            }
        }
    }

    pub(super) fn below_global_cap(&self, category: Category) -> bool {
        let count = self.global.get(slot_of(category)).copied().unwrap_or(0);
        count < VanillaSpawning::cap(category, self.spawnable.count)
    }

    /// Whether any player near the chunk has room for one more.
    pub(super) fn below_local_cap(&self, category: Category, chunk: ChunkPos) -> bool {
        let slot = slot_of(category);
        self.players
            .iter()
            .zip(&self.local)
            .any(|(player, counts)| {
                let count = counts.get(slot).copied().unwrap_or(0);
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
            .map(|&(at, c)| c / distance_sq(at.map(f64::from), pos.map(f64::from)).sqrt())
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

fn slot_of(category: Category) -> usize {
    let mut all = Category::ALL.iter();
    all.position(|&c| c == category).unwrap_or_default()
}

/// The chunks within eight of any player, which the cap of the world grows with. They are
/// counted again only when a player is in another chunk.
#[derive(Default)]
struct Spawnable {
    /// The chunk of each player.
    centres: Vec<ChunkPos>,
    next: Vec<ChunkPos>,
    count: usize,
}

impl Spawnable {
    fn update(&mut self, players: &[Vec3]) {
        self.next.clear();
        self.next.extend(
            players
                .iter()
                .map(|p| ChunkPos::of_block(d2i(p.x.floor()), d2i(p.z.floor()))),
        );
        if self.next == self.centres {
            return;
        }
        std::mem::swap(&mut self.centres, &mut self.next);
        let mut chunks = BTreeSet::new();
        for at in &self.centres {
            for x in at.x - 8..=at.x + 8 {
                chunks.extend((at.z - 8..=at.z + 8).map(|z| (x, z)));
            }
        }
        self.count = chunks.len();
    }
}
