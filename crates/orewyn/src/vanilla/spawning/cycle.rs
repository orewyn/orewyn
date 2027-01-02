//! The cycle itself, as in vanilla: count the mobs, then try each category in each chunk that its
//! caps allow.

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::spawning::{Cycle, Group, NewMob, SpawnView};
use orewyn_shared::world::{ChunkPos, ticks::TickRandom};

use super::Category;
use super::VanillaSpawning;
use super::data::Entry;
use super::place::{Place, distance_sq};
use super::plugin;
use super::tally::Tally;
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
    pub(super) cycle: &'a Cycle<'a>,
    pub(super) tally: &'a mut Tally,
    pub(super) random: LegacyRandom,
    pub(super) spawned: Vec<NewMob>,
    /// The bodies of the mobs of this cycle.
    pub(super) fresh: Vec<Aabb>,
}

/// The middle of the floor of the block at `pos`.
fn feet_of([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// The lists of a cycle, which keep their room for the next one.
#[derive(Default)]
pub(super) struct Buffers {
    tally: Tally,
    /// The chunks of the cycle in the order they are tried.
    order: Vec<ChunkPos>,
}

pub(super) fn run(
    spawning: &VanillaSpawning,
    view: &dyn SpawnView,
    cycle: &Cycle<'_>,
) -> Vec<NewMob> {
    // Taken out, so that no lock is held while the cycle runs: a second cycle at the same
    // time starts with empty lists.
    let kept = spawning.buffers.lock().map(|mut b| std::mem::take(&mut *b));
    let mut buffers = kept.unwrap_or_default();
    let spawned = run_with(spawning, view, cycle, &mut buffers);
    if let Ok(mut kept) = spawning.buffers.lock() {
        *kept = buffers;
    }
    spawned
}

fn run_with(
    spawning: &VanillaSpawning,
    view: &dyn SpawnView,
    cycle: &Cycle<'_>,
    Buffers { tally, order }: &mut Buffers,
) -> Vec<NewMob> {
    tally.count_all(spawning, view, cycle);
    let mut run = Run {
        spawning,
        view,
        cycle,
        tally,
        random: LegacyRandom::new(0),
        spawned: Vec::new(),
        fresh: Vec::new(),
    };
    let open = Category::ALL.map(|c| {
        let open = (cycle.monsters || c.friendly())
            && (!c.persistent() || cycle.tick.is_multiple_of(ANIMAL_PERIOD))
            && run.tally.below_global_cap(c);
        open.then_some(c)
    });
    if open.iter().all(Option::is_none) {
        return Vec::new();
    }
    order.clear();
    order.extend_from_slice(cycle.chunks);
    run.stream([0, 0]).shuffle(order);
    for &chunk in order.iter() {
        run.random = run.stream([chunk.x, chunk.z]);
        for category in open.into_iter().flatten() {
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
            spawner: false,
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
        let mut herd = Group::default();
        let mut max = d2i(f64::from(self.random.next_float() * 4.0).ceil());
        let mut tried = 0;
        while tried < max {
            tried += 1;
            x += self.random.next_int_bounded(6) - self.random.next_int_bounded(6);
            z += self.random.next_int_bounded(6) - self.random.next_int_bounded(6);
            let feet = feet_of([x, y, z]);
            let players = self.cycle.players.iter();
            let nearest = players
                .map(|p| distance_sq((*p).into(), feet))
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
            let cost = self.cost(picked, [x, y, z]);
            self.spawn(kind, picked, cost, feet, yaw, &mut herd);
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
        let centre = feet_of(pos);
        let kept_clear = self.cycle.spawn_point.is_some_and(|s| {
            let middle = [s.x.floor() + 0.5, s.y.floor() + 0.5, s.z.floor() + 0.5];
            distance_sq(middle, centre) < 576.0
        });
        nearest_sq > 576.0 && !kept_clear && (at == chunk || self.simulated(at))
    }

    fn valid(&mut self, category: Category, entry: Entry, pos: [i32; 3], nearest_sq: f64) -> bool {
        let Some(kind) = self.spawning.data.kinds.get(entry.kind) else {
            return false;
        };
        let rule = entry.rule.and_then(|r| self.cycle.rules.get(r).copied());
        let distance = f64::from(category.despawn_distance());
        let too_far = nearest_sq > distance * distance;
        if too_far && (rule.is_some() || !kind.far || kind.traits.removable(1)) {
            return false;
        }
        // The list may differ from the one of the biome that the type was drawn in.
        if !self.list(category, pos).is_some_and(|l| l.contains(&entry)) {
            return false;
        }
        let mut random = self.random.clone();
        let place = self.place(pos);
        let feet = feet_of(pos);
        let ok = place.holds(kind)
            && rule.map_or_else(
                || place.allows(kind, &mut random),
                |r| plugin::meets(&place, r),
            )
            && place.fits(kind, feet)
            && !self.fresh_overlaps(kind, feet)
            && (rule.is_some() || place.liked(kind))
            && self.tally.affords(self.cost(entry, pos), pos);
        self.random = random;
        ok
    }
}
