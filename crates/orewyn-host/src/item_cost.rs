//! `item-cost` and `dispense-answer` of `orewyn:block/behaviour`, apart from the copy of the plugin: their names
//! would shadow the trait that the derive asks for.

use orewyn_shared::world::behaviour::{DispenseAnswer, Held};
use wasmtime::component::{ComponentType, Lift, Lower};

/// What the use costs.
#[derive(ComponentType, Lift, Lower)]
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

/// `dispense-answer` of `orewyn:block/behaviour`.
#[derive(ComponentType, Lift, Lower)]
#[component(variant)]
pub(super) enum WitDispense {
    #[component(name = "used")]
    Used(WitCost),
    #[component(name = "refused")]
    Refused,
}

impl From<WitDispense> for DispenseAnswer {
    fn from(answer: WitDispense) -> Self {
        match answer {
            WitDispense::Used(cost) => Self::Used(cost.into()),
            WitDispense::Refused => Self::Refused,
        }
    }
}

impl WitCost {
    fn of(held: &Held) -> Option<Self> {
        Some(match held {
            Held::Keep => Self::Keep,
            Held::UseOne => Self::UseOne,
            Held::Damage(by) => Self::Damage(*by),
            Held::Becomes(item) => Self::Becomes(item.clone()),
            // Only the providers of the core edit an item.
            Held::Edited(_) => return None,
        })
    }
}

impl WitDispense {
    /// The answer as the plugin that asked gets it.
    pub(super) fn of(answer: &DispenseAnswer) -> Option<Self> {
        match answer {
            DispenseAnswer::Used(held) => WitCost::of(held).map(Self::Used),
            DispenseAnswer::Refused => Some(Self::Refused),
        }
    }
}
