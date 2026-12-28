//! `orewyn:block/behaviour.footstep`, which no bindings of the host are made for. It has a
//! module of its own, because the derive needs the name `Copy` for the trait.

use wasmtime::component::{ComponentType, Lower};

use super::target::target_to_wit;
use crate::kernel::Footstep;
use crate::plugin::host::bindings::orewyn::player::events as pe;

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
