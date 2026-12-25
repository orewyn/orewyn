//! The status effects of a mob, as vanilla's `active_effects` and `AbsorptionAmount`.

use orewyn_shared::world::{SavedEffect, SavedEntity};

use crate::model::EffectInstance;
use crate::storage::anvil::effects::{read_effects, write_effects};
use crate::wire::NbtCompound;

const ACTIVE: &str = "active_effects";
const ABSORPTION: &str = "AbsorptionAmount";

pub(super) fn read(nbt: &NbtCompound) -> Vec<SavedEffect> {
    read_effects(nbt).0.iter().map(Into::into).collect()
}

pub(super) fn absorption(nbt: &NbtCompound) -> f32 {
    read_effects(nbt).1
}

/// Leaves a compound without effects alone, so that it is written as it was.
pub(super) fn write(out: &mut NbtCompound, saved: &SavedEntity) {
    let none = saved.effects.is_empty() && saved.absorption <= 0.0;
    if none && out.get(ACTIVE).is_none() && out.get(ABSORPTION).is_none() {
        return;
    }
    let effects: Vec<EffectInstance> = saved
        .effects
        .iter()
        .filter_map(EffectInstance::of_saved)
        .collect();
    write_effects(out, &effects, saved.absorption);
}
