//! 3828: a trade without a second price has no `buyB`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{
    compound_at, ensure_namespaced, int_at, str_at,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, each};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3828, "empty trade items")
};

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "Offers", |offers| {
        each(offers, "Recipes", |trade| {
            let empty = compound_at(trade, "buyB").is_some_and(|b| {
                let id = str_at(b, "id").map(ensure_namespaced);
                matches!(id.as_deref(), None | Some("minecraft:air"))
                    || int_at(b, "count").unwrap_or(0) == 0
            });
            if empty {
                trade.remove("buyB");
            }
            Ok(())
        })
    })
}
