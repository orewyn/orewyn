//! What the mobs of a world are and who chooses for them.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::{MobAnswer, MobBatch, MobMind, MobRules, Monster, Mount, SpawnList};

/// Mobs whose minds are elsewhere and choose all at once, as a plugin's do.
pub trait RemoteMobs: Send + Sync {
    /// What the mobs of `batch`, which are in `world`, do. A mob without an answer stands
    /// still.
    fn think(&self, world: &str, batch: &MobBatch) -> Vec<MobAnswer>;
}

/// The mobs of a world: what they are and what they do.
pub trait NativeMobs: Send + Sync + core::fmt::Debug {
    /// The ID of the plugin that runs the mobs. `None` is for the built-in ones.
    fn plugin(&self) -> Option<&str> {
        None
    }
    /// The spawn lists that the spawn cycle reads instead of those of the vanilla data. `None`
    /// keeps the data's lists. `None` also stands for a provider that has not said yet.
    fn spawns(&self) -> Option<&[SpawnList]> {
        None
    }
    /// The minds, when they are not those of [`NativeMobs::mind`].
    fn remote(&self) -> Option<&dyn RemoteMobs> {
        None
    }
    /// Whether the mobs of a type act.
    fn runs(&self, kind: &str) -> bool {
        self.mind(kind, 0).is_some()
    }
    /// The mind of a new mob of a type, without `minecraft:`. `None` is for a type that does not
    /// act, or that the config turns off.
    fn mind(&self, kind: &str, seed: u64) -> Option<Box<dyn MobMind>>;
    /// Whether the item is food that a mob of the type breeds and grows by.
    fn eats(&self, kind: &str, item: &str) -> bool;
    /// The `max_health` of a mob of the type, which some have more of when tamed. `None` is for one
    /// that cannot be hurt.
    fn health(&self, kind: &str, tamed: bool) -> Option<f32>;
    /// The `movement_speed` of a mob of the type that has none of its own, which its mind
    /// moves it by. `None` is for one whose mind does not say.
    fn speed(&self, _kind: &str) -> Option<f32> {
        None
    }
    /// The `attack_damage` of a mob that turns on whoever hurts it. `None` is for one that does
    /// not.
    fn bite(&self, kind: &str) -> Option<f32>;
    /// What a mob of the type has as a monster. `None` is for one that is none.
    fn monster(&self, kind: &str) -> Option<Monster>;
    /// The item that tames a mob of the type. `None` is for one that cannot be tamed.
    fn tamed_by(&self, kind: &str) -> Option<&str>;
    /// How a mob of the type breeds, is tamed and sheared, grazes and lays, for mobs that a
    /// plugin runs. `None` keeps the rules of vanilla.
    fn rules(&self, _kind: &str) -> Option<MobRules> {
        None
    }
    /// The loose items that the mind of a mob of the type is told of and can take.
    fn wants(&self, _kind: &str) -> &[String] {
        &[]
    }
    /// Whether a click with the item on a mob of the type goes to its mind.
    fn answers_click(&self, _kind: &str, _item: &str) -> bool {
        false
    }

    /// How players ride a mob of `kind`, where a plugin runs it and says so.
    fn mount(&self, _kind: &str) -> Option<Mount> {
        None
    }
    /// Whether a player can lead a mob of the type on a leash.
    fn leashes(&self, kind: &str) -> bool;
    /// Whether a mob of the type explodes beside its target, and so wants to know whether
    /// it sees it.
    fn swells(&self, kind: &str) -> bool;
    /// The blocks that a mob of the type gathers nectar from. `None` is for one that lives in no
    /// hive.
    fn forages(&self, kind: &str) -> Option<Vec<String>>;
}
