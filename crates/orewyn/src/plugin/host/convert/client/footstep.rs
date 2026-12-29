//! The records `footstep` and `held-use` of `orewyn:block/behaviour`, which no bindings of the
//! host are made for. They have a module of their own, because the derive needs the name `Copy`
//! for the trait.

use wasmtime::component::{ComponentType, Lower};

use super::target::target_to_wit;
use crate::kernel::{Footstep, HeldCall};
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::host_level::WitWorld;

#[derive(ComponentType, Lower)]
#[component(record)]
pub(in crate::plugin::host) struct WitStep {
    at: u64,
    who: pe::HitTarget,
    sneaking: bool,
    fallen: f64,
}

impl From<&Footstep> for WitStep {
    fn from(step: &Footstep) -> Self {
        Self {
            at: step.at,
            who: target_to_wit(&step.who),
            sneaking: step.sneaking,
            fallen: step.fallen,
        }
    }
}

#[derive(ComponentType, Lower)]
#[component(record)]
pub(in crate::plugin::host) struct WitHeld {
    at: u64,
    player: WitWorld, // A handle record has the shape of a world handle.
    face: u8,
    #[component(name = "off-hand")]
    off_hand: bool,
    item: String,
    ticks: u32,
}

impl From<&HeldCall> for WitHeld {
    fn from(held: &HeldCall) -> Self {
        Self {
            at: held.at,
            player: held.player.into(),
            face: held.face,
            off_hand: held.off_hand,
            item: held.item.clone(),
            ticks: held.ticks,
        }
    }
}
