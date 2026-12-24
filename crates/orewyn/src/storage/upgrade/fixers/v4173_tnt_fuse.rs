//! 4173: the TNT minecart's `TNTFuse` is now `fuse`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, rename_key};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4173, "TNT minecart fuse")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:tnt_minecart") {
        rename_key(c, "TNTFuse", "fuse");
    }
    Ok(())
}
