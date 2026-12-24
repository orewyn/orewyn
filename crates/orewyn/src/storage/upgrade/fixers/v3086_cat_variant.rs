//! 3086: a cat's numbered `CatType` becomes the named `variant`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, number, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3086, "cat variants")
};

/// Type 0 is the first; an unknown number is a tabby.
const VARIANTS: &str = "tabby black red siamese british calico persian ragdoll white jellie \
    all_black";

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if !is_id(c, "minecraft:cat") {
        return Ok(());
    }
    if let Some(mut value) = c.remove("CatType") {
        if let Some(n) = number(&value) {
            let name = usize::try_from(n)
                .ok()
                .and_then(|n| VARIANTS.split_whitespace().nth(n))
                .unwrap_or("tabby");
            value = text_tag(format!("minecraft:{name}"));
        }
        c.insert("variant", value);
    }
    Ok(())
}
