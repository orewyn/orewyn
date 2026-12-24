//! What the steps do to the entities inside spawners, beehives and items. `Fixer`
//! has no entity hook, so the steps that have one are listed here.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::fixers::{
    v3568_effects, v4055_attribute_ids, v4290_unflatten_text, v4291_hover_and_flags,
    v4292_text_events, v4301_equipment, v4888_name_tag,
};

/// Applies the entity part of `fixer`.
// ponytail: entity fixers beyond these (attribute UUIDs, variants, saddles, drop
// chances) come with entity data in 0.3.0, as a `Fixer` hook.
pub(crate) fn apply(fixer: &Fixer, entity: &mut NbtCompound) -> Result<(), FixError> {
    let steps: [(&Fixer, crate::storage::upgrade::fixer::Apply); 7] = [
        (&v3568_effects::FIXER, v3568_effects::entity),
        (&v4055_attribute_ids::FIXER, v4055_attribute_ids::entity),
        (&v4290_unflatten_text::FIXER, v4290_unflatten_text::entity),
        (&v4291_hover_and_flags::FIXER, v4291_hover_and_flags::entity),
        (&v4292_text_events::FIXER, v4292_text_events::entity),
        (&v4301_equipment::FIXER, v4301_equipment::entity),
        (&v4888_name_tag::FIXER, v4888_name_tag::entity),
    ];
    steps
        .iter()
        .find(|(step, _)| step.name == fixer.name)
        .map_or(Ok(()), |(_, f)| f(entity))
}
