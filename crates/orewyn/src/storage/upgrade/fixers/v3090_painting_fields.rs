//! 3090: a painting's `Motive` and `Facing` become `variant` and `facing`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, rename_key};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3090, "painting fields")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:painting") {
        rename_key(c, "Motive", "variant");
        rename_key(c, "Facing", "facing");
    }
    Ok(())
}
