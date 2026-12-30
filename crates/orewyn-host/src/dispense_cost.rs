//! `dispense-cost` of `orewyn:block/behaviour`, apart from the copy of the plugin: its name
//! would shadow the trait that the derive asks for.

use orewyn_shared::world::behaviour::Held;
use wasmtime::component::{ComponentType, Lift};

/// What the dispenser pays.
#[derive(ComponentType, Lift)]
#[component(variant)]
pub(super) enum WitCost {
    #[component(name = "keep")]
    Keep,
    #[component(name = "use-one")]
    UseOne,
    #[component(name = "damage")]
    Damage(u32),
    #[component(name = "becomes")]
    Becomes(String),
}

impl From<WitCost> for Held {
    fn from(cost: WitCost) -> Self {
        match cost {
            WitCost::Keep => Self::Keep,
            WitCost::UseOne => Self::UseOne,
            WitCost::Damage(by) => Self::Damage(by),
            WitCost::Becomes(item) => Self::Becomes(item),
        }
    }
}
