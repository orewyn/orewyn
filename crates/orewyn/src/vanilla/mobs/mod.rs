//! `vanilla:mobs`: the vanilla mobs that act, one module each, on the shared [`behaviour`]
//! ([ADR 0670](../../../docs/adr/0670-the-vanilla-mobs-are-a-native-module.md)). Each mob has
//! the ID `vanilla:mobs/<name>`, which `[plugins]` turns off alone, or all with `vanilla:mobs`.
//!
//! `ponytail:` they are what a new mob of 26.4.1 does without the goals that need an owner or
//! anger. Upgrade path: issue 212.

pub mod behaviour;
mod chicken;
mod cow;
mod mooshroom;
mod pig;
mod sheep;

use orewyn_shared::world::mobs::{MobMind, NativeMobs};

use behaviour::{Animal, Mind};

/// Every mob that acts: its type name and what it is.
const MOBS: [(&str, Animal); 5] = [
    ("chicken", chicken::CHICKEN),
    ("cow", cow::COW),
    ("mooshroom", mooshroom::MOOSHROOM),
    ("pig", pig::PIG),
    ("sheep", sheep::SHEEP),
];

/// The type names of the mobs that act, for the toggles.
pub fn names() -> impl Iterator<Item = &'static str> {
    MOBS.iter().map(|(name, _)| *name)
}

/// The mobs that are on.
#[derive(Debug)]
pub struct VanillaMobs {
    on: Vec<(&'static str, Animal)>,
}

impl VanillaMobs {
    /// The mobs whose type name `on` accepts.
    #[must_use]
    pub fn new(on: impl Fn(&str) -> bool) -> Self {
        let on = MOBS.into_iter().filter(|(name, _)| on(name)).collect();
        Self { on }
    }
}

impl NativeMobs for VanillaMobs {
    fn mind(&self, kind: &str, seed: u64) -> Option<Box<dyn MobMind>> {
        let (_, animal) = self.on.iter().find(|(name, _)| *name == kind)?;
        Some(Box::new(Mind::new(*animal, seed)))
    }

    fn eats(&self, kind: &str, item: &str) -> bool {
        let on = self.on.iter().find(|(name, _)| *name == kind);
        on.is_some_and(|(_, animal)| animal.feeds.contains(&item))
    }

    fn health(&self, kind: &str) -> Option<f32> {
        let on = self.on.iter().find(|(name, _)| *name == kind);
        on.map(|(_, animal)| animal.health)
    }

    fn leashes(&self, kind: &str) -> bool {
        self.on.iter().any(|(name, _)| *name == kind)
    }
}
