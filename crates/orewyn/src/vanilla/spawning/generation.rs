//! The animals of a newly generated chunk: `NaturalSpawner.spawnMobsForChunkGeneration`
//! ([ADR-0408](../../../../../docs/adr/ADR-0408-animals-of-new-chunks.md)).

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::HeightmapKind;
use orewyn_shared::world::spawning::{Cycle, Group, NewMob, SpawnView, Spawning};

use super::data::{Entry, Kind};
use super::kinds::Placement;
use super::looks::roll;
use super::place::Place;
use super::{Category, VanillaSpawning};
use crate::vanilla::worldgen::math::java::{d2f, d2i};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// Positions that one animal tries before the herd goes on to the next.
const ATTEMPTS: u32 = 4;

struct Herds<'a> {
    spawning: &'a VanillaSpawning,
    view: &'a dyn SpawnView,
    cycle: &'a Cycle<'a>,
    /// The decoration random of the chunk, which draws what vanilla draws from it.
    random: LegacyRandom,
    /// Vanilla's level random, which no run repeats; only the ocelot rule reads it here.
    level: LegacyRandom,
    /// The lowest block of the chunk on x and z.
    corner: [i32; 2],
    spawned: Vec<NewMob>,
}

pub(super) fn run(
    spawning: &VanillaSpawning,
    view: &dyn SpawnView,
    cycle: &Cycle<'_>,
    chunk: ChunkPos,
) -> Vec<NewMob> {
    if !spawning.natural {
        return Vec::new();
    }
    let corner = [chunk.x << 4, chunk.z << 4];
    // Vanilla reads the list and the chance at the top of the chunk's lowest corner, as an
    // environment attribute: from the noise biome there, with no jitter.
    let Some(biome) = view.biome([corner[0], view.max_y(), corner[1]]) else {
        return Vec::new();
    };
    let Some(biome) = spawning.data.biomes.get(biome as usize) else {
        return Vec::new();
    };
    let Some(list) = biome.lists.get(Category::Creature.name()) else {
        return Vec::new();
    };
    let total: u32 = list.iter().map(|e| e.weight).sum();
    let Ok(total) = i32::try_from(total) else {
        return Vec::new();
    };
    if total == 0 {
        return Vec::new();
    }
    let random = decoration_random(cycle.seed, corner);
    let mut herds = Herds {
        spawning,
        view,
        cycle,
        level: random.clone(),
        random,
        corner,
        spawned: Vec::new(),
    };
    while herds.random.next_float() < biome.animals {
        let mut pick = herds.random.next_int_bounded(total).unsigned_abs();
        let entry = list.iter().find(|e| {
            let found = pick < e.weight;
            pick = pick.wrapping_sub(e.weight);
            found
        });
        if let Some(&entry) = entry {
            herds.herd(entry);
        }
    }
    herds.spawned
}

/// `setDecorationSeed` of a `WorldgenRandom` over a legacy source.
fn decoration_random(seed: i64, [x, z]: [i32; 2]) -> LegacyRandom {
    let mut random = LegacyRandom::new(seed);
    let (a, b) = (random.next_long() | 1, random.next_long() | 1);
    let mixed = i64::from(x)
        .wrapping_mul(a)
        .wrapping_add(i64::from(z).wrapping_mul(b));
    LegacyRandom::new(mixed ^ seed)
}

impl Herds<'_> {
    fn place(&self, pos: [i32; 3]) -> Place<'_> {
        Place {
            spawning: self.spawning,
            view: self.view,
            cycle: self.cycle,
            pos,
            spawner: false,
        }
    }

    fn herd(&mut self, entry: Entry) {
        let spawning = self.spawning;
        let Some(kind) = spawning.data.kinds.get(entry.kind) else {
            return;
        };
        let count = super::light::sample(entry.count, &mut self.random);
        let [x0, z0] = self.corner;
        let start = [
            x0 + self.random.next_int_bounded(16),
            z0 + self.random.next_int_bounded(16),
        ];
        let [mut x, mut z] = start;
        let mut group = Group::default();
        for _ in 0..count {
            for _ in 0..ATTEMPTS {
                let done = match self.attempt(kind, x, z, &mut group) {
                    Attempt::Refused => continue,
                    Attempt::Missed => false,
                    Attempt::Spawned => true,
                };
                x += self.step();
                z += self.step();
                while !(x0..x0 + 16).contains(&x) || !(z0..z0 + 16).contains(&z) {
                    x = start[0] + self.step();
                    z = start[1] + self.step();
                }
                if done {
                    break;
                }
            }
        }
    }

    /// `random.nextInt(5) - random.nextInt(5)`.
    fn step(&mut self) -> i32 {
        self.random.next_int_bounded(5) - self.random.next_int_bounded(5)
    }

    fn attempt(&mut self, kind: &Kind, x: i32, z: i32, group: &mut Group) -> Attempt {
        let Some(y) = self.height(kind, x, z) else {
            return Attempt::Missed;
        };
        if !self.place([x, y, z]).holds(kind) {
            return Attempt::Missed;
        }
        let [x0, z0] = self.corner.map(f64::from);
        // Vanilla holds the width of a type as a `float`.
        let width = f64::from(d2f(kind.width));
        let inside = |v: i32, low: f64| f64::from(v).clamp(low + width, low + 16.0 - width);
        let feet = [inside(x, x0), f64::from(y), inside(z, z0)];
        let block = [d2i(feet[0].floor()), y, d2i(feet[2].floor())];
        let mut level = self.level.clone();
        let place = self.place(block);
        let refused = place.collides(kind, feet) || !place.allows(kind, &mut level);
        self.level = level;
        if refused {
            return Attempt::Refused;
        }
        let yaw = self.random.next_float() * 360.0;
        // The animals placed before are in the region's chunk data and in no entity lookup, so
        // vanilla lets two stand in one place.
        let place = self.place(block);
        if !place.liked(kind) || !place.fits(kind, feet) {
            return Attempt::Missed;
        }
        let roll = roll(self.cycle, feet);
        let looks = self
            .spawning
            .looks(self.view, &kind.name, block, roll, group);
        self.spawned.push(NewMob {
            kind: kind.name.clone(),
            position: feet,
            yaw,
            width: kind.width,
            height: kind.height,
            rule: None,
            looks: Some(looks),
        });
        Attempt::Spawned
    }

    /// `getTopNonCollidingPos`.
    fn height(&self, kind: &Kind, x: i32, z: i32) -> Option<i32> {
        let map = match kind.name.as_str() {
            "ocelot" | "parrot" => HeightmapKind::MotionBlocking,
            _ => HeightmapKind::MotionBlockingNoLeaves,
        };
        let mut y = self.view.surface(x, z, map)?;
        if self.place([x, y, z]).dimension().ceiling {
            let air = |y: i32| self.place([x, y, z]).block().flags & super::data::AIR != 0;
            while y > self.view.min_y() && !air(y - 1) {
                y -= 1;
            }
            y -= 1;
            while y > self.view.min_y() && air(y - 1) {
                y -= 1;
            }
        }
        let below = self.place([x, y - 1, z]);
        let lower = kind.traits.placement == Placement::Ground && !below.full_cube();
        Some(if lower { y - 1 } else { y })
    }
}

enum Attempt {
    /// A block or a spawn rule refuses the place: vanilla tries it again.
    Refused,
    /// No animal appears, and the herd moves on.
    Missed,
    Spawned,
}
