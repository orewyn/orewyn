//! `vanilla:mobs`: the vanilla mobs that act, one module each, on the shared [`behaviour`]
//! ([ADR 0670](../../../docs/adr/0670-the-vanilla-mobs-are-a-native-module.md)). Each mob has
//! the ID `vanilla:mobs/<name>`, which `[plugins]` turns off alone, or all with `vanilla:mobs`.
//!
//! Fish and squids have minds of their own, [`behaviour::FishMind`] and
//! [`behaviour::SquidMind`].
//!
//! `ponytail:` of the goals that fight, they have only the turn on whoever hurts them.
//! Upgrade path: issue 212.

mod armadillo;
mod bee;
pub mod behaviour;
mod chicken;
mod cow;
mod creeper;
mod fish;
mod goat;
mod mooshroom;
mod pig;
mod rabbit;
mod sheep;
mod squid;
mod wolf;

use orewyn_shared::world::mobs::{MobMind, NativeMobs};

use behaviour::{Animal, FishMind, Mind, SquidMind};

/// Every mob that acts: its type name and what it is.
const MOBS: [(&str, Animal); 11] = [
    ("armadillo", armadillo::ARMADILLO),
    ("bee", bee::BEE),
    ("chicken", chicken::CHICKEN),
    ("cow", cow::COW),
    ("creeper", creeper::CREEPER),
    ("goat", goat::GOAT),
    ("mooshroom", mooshroom::MOOSHROOM),
    ("pig", pig::PIG),
    ("rabbit", rabbit::RABBIT),
    ("sheep", sheep::SHEEP),
    ("wolf", wolf::WOLF),
];

/// The type names of the mobs that act, for the toggles.
pub fn names() -> impl Iterator<Item = &'static str> {
    MOBS.iter()
        .map(|(name, _)| *name)
        .chain(fish::FISH)
        .chain(squid::SQUIDS)
}

/// The mobs that are on.
#[derive(Debug)]
pub struct VanillaMobs {
    on: Vec<(&'static str, Animal)>,
    fish: Vec<&'static str>,
    squids: Vec<&'static str>,
}

impl VanillaMobs {
    /// The mobs whose type name `on` accepts.
    #[must_use]
    pub fn new(on: impl Fn(&str) -> bool) -> Self {
        let fish = fish::FISH.into_iter().filter(|name| on(name)).collect();
        let squids = squid::SQUIDS.into_iter().filter(|name| on(name)).collect();
        let on = MOBS.into_iter().filter(|(name, _)| on(name)).collect();
        Self { on, fish, squids }
    }

    fn animal(&self, kind: &str) -> Option<&Animal> {
        let on = self.on.iter().find(|(name, _)| *name == kind);
        on.map(|(_, animal)| animal)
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
        let animal = self.animal(kind)?;
        let tamed = animal.fights.filter(|_| tamed);
        tamed.map_or(animal.health, |f| Some(f.tamed_health))
    }

    fn bite(&self, kind: &str) -> Option<f32> {
        Some(self.animal(kind)?.fights?.damage)
    }

    fn tamed_by(&self, kind: &str) -> Option<&str> {
        self.animal(kind)?.tamed_by
    }

    fn leashes(&self, kind: &str) -> bool {
        self.animal(kind).is_some_and(|a| a.hostile.is_none())
    }

    fn hunts(&self, kind: &str) -> Option<f64> {
        Some(self.animal(kind)?.hostile?.sight)
    }

    fn forages(&self, kind: &str) -> Option<&[&str]> {
        let animal = self.animal(kind)?;
        animal.hive.then_some(animal.food)
    }
}
