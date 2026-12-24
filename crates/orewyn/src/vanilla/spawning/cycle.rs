//! The cycle itself, as `NaturalSpawner` runs it: count the mobs, then try each category in
//! each chunk that its caps allow.

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::{Cycle, NewMob, SpawnView};
use orewyn_shared::world::{ChunkPos, ticks::TickRandom};

use super::VanillaSpawning;
use super::category::Category;
use super::data::{Entry, Kind};
use super::place::{Place, distance_sq};
use super::tally::{Tally, cost};
use crate::vanilla::worldgen::math::java::d2i;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The chunks within eight of one player: 17 by 17, which the caps are stated for.
pub(super) const CHUNKS_OF_ONE_PLAYER: usize = 289;

/// Keeps the random numbers of the cycle apart from others of the same tick.
const SALT: u64 = 0x5350_4157;

/// Ticks between two cycles that spawn animals.
const ANIMAL_PERIOD: u64 = 400;

pub(super) struct Run<'a> {
    pub(super) spawning: &'a VanillaSpawning,
    pub(super) view: &'a dyn SpawnView,
    cycle: &'a Cycle<'a>,
    tally: Tally,
    pub(super) random: LegacyRandom,
    spawned: Vec<NewMob>,
    /// The bodies of the mobs of this cycle.
    fresh: Vec<Aabb>,
}

pub(super) fn run(
    spawning: &VanillaSpawning,
    view: &dyn SpawnView,
    cycle: &Cycle<'_>,
) -> Vec<NewMob> {
    let mut run = Run {
        spawning,
        view,
        cycle,
        tally: Tally::new(spawning, view, cycle),
        random: LegacyRandom::new(0),
        spawned: Vec::new(),
        fresh: Vec::new(),
    };
    let open: Vec<Category> = Category::ALL
        .into_iter()
        .filter(|&c| cycle.monsters || c.friendly())
        .filter(|&c| !c.persistent() || cycle.tick.is_multiple_of(ANIMAL_PERIOD))
        .filter(|&c| run.tally.below_global_cap(c))
        .collect();
    if open.is_empty() {
        return Vec::new();
    }
    let mut chunks: Vec<ChunkPos> = cycle.chunks.to_vec();
    let mut order = run.stream([0, 0]);
    order.shuffle(&mut chunks);
    for chunk in chunks {
        run.random = run.stream([chunk.x, chunk.z]);
        for &category in &open {
            if run.tally.below_local_cap(category, chunk) {
                run.spawn_in(category, chunk);
            }
        }
    }
    run.spawned
}

impl Run<'_> {
    /// The random numbers of one place in this tick of this world.
    fn stream(&self, [x, z]: [i32; 2]) -> LegacyRandom {
        let part = |v: i32| u64::from(v.cast_unsigned());
        let seed = self.cycle.seed.cast_unsigned();
        let mut mixed = TickRandom::new(&[seed, self.cycle.tick, SALT, part(x), part(z)]);
        LegacyRandom::new(mixed.next_u64().cast_signed())
    }

    pub(super) fn place(&self, pos: [i32; 3]) -> Place<'_> {
        Place {
            spawning: self.spawning,
            view: self.view,
            cycle: self.cycle,
            pos,
        }
    }

    /// One attempt for a category in a chunk: three groups around a random position.
    fn spawn_in(&mut self, category: Category, chunk: ChunkPos) {
        let x = (chunk.x << 4) + self.random.next_int_bounded(16);
        let z = (chunk.z << 4) + self.random.next_int_bounded(16);
        let Some(top) = self.view.top(x, z) else {
            return;
        };
        let y = self
            .random
            .next_int_between_inclusive(self.view.min_y(), top.max(self.view.min_y()));
        if y < self.view.min_y() + 1 || self.place([x, y, z]).conductor() {
            return;
        }
        let mut cluster = 0;
        for _ in 0..3 {
            if self.group(category, chunk, [x, y, z], &mut cluster) {
                return;
            }
        }
    }

    /// One group, wandering from `start`. Returns whether the attempt is over.
    fn group(
        &mut self,
        category: Category,
        chunk: ChunkPos,
        [mut x, y, mut z]: [i32; 3],
        cluster: &mut u32,
    ) -> bool {
        let mut entry: Option<Entry> = None;
        let mut max = d2i(f64::from(self.random.next_float() * 4.0).ceil());
        let mut tried = 0;
        while tried < max {
            tried += 1;
            x += self.random.next_int_bounded(6) - self.random.next_int_bounded(6);
            z += self.random.next_int_bounded(6) - self.random.next_int_bounded(6);
            let feet = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
            let players = self.cycle.players.iter();
            let nearest = players
                .map(|p| distance_sq(*p, feet))
                .min_by(f64::total_cmp);
            let Some(nearest) = nearest.filter(|&d| self.far_enough(chunk, [x, y, z], d)) else {
                continue;
            };
            if entry.is_none() {
                entry = self.pick(category, [x, y, z]);
                max = entry.map_or(0, |e| self.size(e.count));
            }
            let Some(picked) = entry else {
                break;
            };
            if !self.valid(category, picked, [x, y, z], nearest) {
                continue;
            }
            let Some(kind) = self.spawning.data.kinds.get(picked.kind) else {
                break;
            };
            let yaw = self.random.next_float() * 360.0;
            let cost = cost(self.spawning, self.view, picked.kind, [x, y, z]);
            self.spawn(kind, cost, feet, yaw);
            *cluster += 1;
            if *cluster >= kind.traits.cluster {
                return true;
            }
        }
        false
    }

    fn size(&mut self, count: (u32, u32)) -> i32 {
        i32::try_from(super::light::sample(count, &mut self.random)).unwrap_or(0)
    }

    /// Whether a chunk is one of those of the cycle, which are in the order of x, then z.
    fn simulated(&self, at: ChunkPos) -> bool {
        let order = |c: &ChunkPos| (c.x, c.z);
        self.cycle
            .chunks
            .binary_search_by_key(&order(&at), order)
            .is_ok()
    }

    /// More than 24 blocks from every player and from the spawn point, in a chunk that is
    /// simulated.
    fn far_enough(&self, chunk: ChunkPos, pos: [i32; 3], nearest_sq: f64) -> bool {
        let at = ChunkPos::of_block(pos[0], pos[2]);
        let centre = [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]),
            f64::from(pos[2]) + 0.5,
        ];
        let kept_clear = self.cycle.spawn_point.is_some_and(|s| {
            let middle = [s[0].floor() + 0.5, s[1].floor() + 0.5, s[2].floor() + 0.5];
            distance_sq(middle, centre) < 576.0
        });
        nearest_sq > 576.0 && !kept_clear && (at == chunk || self.simulated(at))
    }

    fn valid(&mut self, category: Category, entry: Entry, pos: [i32; 3], nearest_sq: f64) -> bool {
        let Some(kind) = self.spawning.data.kinds.get(entry.kind) else {
            return false;
        };
        let distance = f64::from(kind.category.despawn_distance());
        let too_far = nearest_sq > distance * distance;
        if too_far && (!kind.far || kind.traits.removable(1)) {
            return false;
        }
        // The list may differ from the one of the biome that the type was drawn in.
        if !self.list(category, pos).is_some_and(|l| l.contains(&entry)) {
            return false;
        }
        let mut random = self.random.clone();
        let place = self.place(pos);
        let feet = [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]),
            f64::from(pos[2]) + 0.5,
        ];
        let ok = place.holds(kind)
            && place.allows(kind, &mut random)
            && place.fits(kind, feet)
            && !self.fresh_overlaps(kind, feet)
            && place.liked(kind)
            && self
                .tally
                .affords(cost(self.spawning, self.view, entry.kind, pos), pos);
        self.random = random;
        ok
    }

    fn fresh_overlaps(&self, kind: &Kind, feet: [f64; 3]) -> bool {
        let body = Aabb::of_entity(feet, kind.width, kind.height);
        self.fresh.iter().any(|b| b.intersects(&body))
    }

    fn spawn(&mut self, kind: &Kind, cost: Option<(f64, f64)>, feet: [f64; 3], yaw: f32) {
        self.fresh
            .push(Aabb::of_entity(feet, kind.width, kind.height));
        self.tally.add(kind, cost, feet);
        self.spawned.push(NewMob {
            kind: kind.name.clone(),
            position: feet,
            yaw,
            width: kind.width,
            height: kind.height,
        });
    }
}
