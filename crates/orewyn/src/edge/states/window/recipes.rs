//! The recipes that a screen needs as it opens.

use super::template;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::model::item::{Cut, Ingredient};
use crate::protocol::generated::play::clientbound::UpdateRecipes;
use crate::protocol::generated::types::{RecipePropertySet, SlotDisplay, StonecutterRecipe};
use crate::protocol::{IdSet, Identifier, PrefixedVec, VarInt, marker};

/// The stonecutter's recipes or the smithing table's item sets; each screen gets its own as
/// it opens. `ponytail:` no furnace sets, which a client only uses to predict shift clicks,
/// and no components on a stonecutter's results. Upgrade path: send all of them when a
/// client joins and after an edit.
pub(super) async fn send(
    io: &mut Io<marker::Play>,
    cuts: &[Cut],
    smithing: Option<&[Ingredient; 3]>,
) -> Result<(), EdgeError> {
    let too_many = || EdgeError::Setup("too many recipes".into());
    let stonecutter = cuts
        .iter()
        .map(|cut| StonecutterRecipe {
            input: IdSet::Ids(cut.input.iter().copied().collect()),
            display: SlotDisplay::ItemStack {
                stack: template(cut.result.kind.id, cut.result.count),
            },
        })
        .collect();
    let names = ["smithing_template", "smithing_base", "smithing_addition"];
    let sets = smithing.into_iter().flat_map(|sets| names.iter().zip(sets));
    let item_sets = sets
        .map(|(name, items)| {
            Ok(RecipePropertySet {
                key: Identifier::new(&format!("minecraft:{name}"))
                    .map_err(|_| EdgeError::Setup("a set name is no ID".into()))?,
                items: PrefixedVec::new(items.iter().copied().map(VarInt).collect())
                    .map_err(|_| too_many())?,
            })
        })
        .collect::<Result<Vec<_>, EdgeError>>()?;
    io.send(&UpdateRecipes {
        item_sets: PrefixedVec::new(item_sets).map_err(|_| too_many())?,
        stonecutter: PrefixedVec::new(stonecutter).map_err(|_| too_many())?,
    })
    .await
}
