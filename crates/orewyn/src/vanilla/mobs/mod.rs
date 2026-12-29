//! `vanilla:mobs`: the vanilla mobs that act, one module each, on the shared [`behaviour`]
//! ([ADR-0240](../../../docs/adr/ADR-0240-the-vanilla-mobs-are-a-native-module.md)). Each mob has
//! the ID `vanilla:mobs/<name>`, which `[plugins]` turns off alone, or all with `vanilla:mobs`.
//!
//! Fish, squids, and slimes with magma cubes have minds of their own, [`behaviour::FishMind`],
//! [`behaviour::SquidMind`] and [`behaviour::CubeMind`].
//!
//! Monsters go for players on sight ([`behaviour::Hunter`]).
//!
//! `ponytail:` of the goals that fight, the animals have only the turn on whoever hurts them.
//! Upgrade path: issue 212.

mod armadillo;
mod bee;
pub mod behaviour;
mod chicken;
mod cow;
mod creeper;
mod cube;
mod fish;
mod pig;
mod rabbit;
mod sheep;
mod squid;
mod wolf;
mod zombie;

use orewyn_shared::world::mobs::{MobMind, Monster, NativeMobs};

use behaviour::{Animal, CubeMind, FishMind, Hunter, Mind, SquidMind};

/// Every mob that acts: its type name and what it is.
const MOBS: [(&str, Animal); 11] = [
    ("armadillo", armadillo::ARMADILLO),
    ("bee", bee::BEE),
    ("chicken", chicken::CHICKEN),
    ("cow", cow::COW),
    ("creeper", creeper::CREEPER),
    ("goat", cow::COW),
    ("mooshroom", cow::COW),
    ("pig", pig::PIG),
    ("rabbit", rabbit::RABBIT),
    ("sheep", sheep::SHEEP),
    ("wolf", wolf::WOLF),
];

/// Every monster: its type name and what it is.
const MONSTERS: [(&str, Hunter); 1] = [("zombie", zombie::ZOMBIE)];

/// The type names of the mobs that act, for the toggles.
pub fn names() -> impl Iterator<Item = &'static str> {
    let monsters = MONSTERS.iter().map(|(name, _)| *name);
    MOBS.iter()
        .map(|(name, _)| *name)
        .chain(fish::FISH)
        .chain(squid::SQUIDS)
        .chain(cube::CUBES)
        .chain(monsters)
}

/// The mobs that are on.
#[derive(Debug)]
pub struct VanillaMobs {
    cubes: Vec<&'static str>,
    on: Vec<(&'static str, Animal)>,
    fish: Vec<&'static str>,
    monsters: Vec<(&'static str, Hunter)>,
    squids: Vec<&'static str>,
}

impl VanillaMobs {
    /// The mobs whose type name `on` accepts.
    #[must_use]
    pub fn new(on: impl Fn(&str) -> bool) -> Self {
        let fish = fish::FISH.into_iter().filter(|name| on(name)).collect();
        let squids = squid::SQUIDS.into_iter().filter(|name| on(name)).collect();
        let monsters = MONSTERS.into_iter().filter(|(name, _)| on(name));
        let cubes = cube::CUBES.into_iter().filter(|name| on(name)).collect();
        Self {
            cubes,
            fish,
            squids,
            monsters: monsters.collect(),
            on: MOBS.into_iter().filter(|(name, _)| on(name)).collect(),
        }
    }

    fn animal(&self, kind: &str) -> Option<&Animal> {
        let on = self.on.iter().find(|(name, _)| *name == kind);
        on.map(|(_, animal)| animal)
    }

    fn hunter(&self, kind: &str) -> Option<&Hunter> {
        let on = self.monsters.iter().find(|(name, _)| *name == kind);
        on.map(|(_, hunter)| hunter)
    }
}

impl NativeMobs for VanillaMobs {
    fn mind(&self, kind: &str, seed: u64) -> Option<Box<dyn MobMind>> {
        if self.fish.contains(&kind) {
            return Some(Box::new(FishMind::new(seed)));
        }
        if self.squids.contains(&kind) {
            return Some(Box::new(SquidMind::new(seed)));
        }
        if self.cubes.contains(&kind) {
            return Some(Box::new(CubeMind::new(kind == cube::MAGMA, seed)));
        }
        if let Some(&hunter) = self.hunter(kind) {
            return Some(Box::new(Mind::hunter(hunter, seed)));
        }
        let animal = self.animal(kind)?;
        Some(Box::new(Mind::new(*animal, seed)))
    }

    fn eats(&self, kind: &str, item: &str) -> bool {
        self.animal(kind).is_some_and(|a| a.feeds.contains(&item))
    }

    fn health(&self, kind: &str, tamed: bool) -> Option<f32> {
        if self.fish.contains(&kind) {
            return Some(fish::HEALTH);
        }
        if self.squids.contains(&kind) {
            return Some(squid::HEALTH);
        }
        if let Some(hunter) = self.hunter(kind) {
            return Some(hunter.health);
        }
        // The kernel reads the size of a cube off it: these are those of the smallest.
        if self.cubes.contains(&kind) {
            return Some(cube::HEALTH);
        }
        let animal = self.animal(kind)?;
        let tamed = animal.fights.filter(|_| tamed);
        tamed.map_or(animal.health, |f| Some(f.tamed_health))
    }

    fn speed(&self, kind: &str) -> Option<f32> {
        let hunts = self.hunter(kind).map(|h| h.speed);
        hunts.or_else(|| Some(self.animal(kind)?.speed))
    }

    fn bite(&self, kind: &str) -> Option<f32> {
        let hunts = self.hunter(kind).map(|h| h.damage);
        let animal = self.animal(kind);
        // A creeper goes for players and never bites them.
        let creeper = animal.and_then(|a| a.hostile).map(|_| 0.0);
        if self.cubes.contains(&kind) {
            return Some(cube::DAMAGE);
        }
        hunts.or(creeper).or_else(|| Some(animal?.fights?.damage))
    }

    fn monster(&self, kind: &str) -> Option<Monster> {
        if self.cubes.contains(&kind) {
            return Some(cube::MONSTER);
        }
        let hostile = self.animal(kind).and_then(|a| a.hostile);
        hostile
            .map(|h| h.monster)
            .or_else(|| Some(self.hunter(kind)?.monster))
    }

    fn tamed_by(&self, kind: &str) -> Option<&str> {
        self.animal(kind)?.tamed_by
    }

    fn leashes(&self, kind: &str) -> bool {
        self.animal(kind).is_some_and(|a| a.hostile.is_none())
    }

    fn swells(&self, kind: &str) -> bool {
        self.animal(kind).is_some_and(|a| a.hostile.is_some())
    }

    fn forages(&self, kind: &str) -> Option<Vec<String>> {
        let animal = self.animal(kind)?;
        animal
            .hive
            .then(|| animal.food.iter().map(|&f| f.to_owned()).collect())
    }
}
