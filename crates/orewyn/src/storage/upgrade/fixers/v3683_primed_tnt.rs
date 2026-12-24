//! 3683: primed TNT names its block, and its fuse is `fuse`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{compound, is_id, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3683, "primed TNT block state")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:tnt") {
        c.insert(
            "block_state",
            compound([("Name", text_tag("minecraft:tnt"))]),
        );
        // Vanilla keeps the old `Fuse` too.
        if let Some(fuse) = c.get("Fuse").cloned() {
            c.insert("fuse", fuse);
        }
    }
    Ok(())
}
