//! 4296: area effect clouds scale their potion's duration.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::is_id;
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4296, "cloud potion duration")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:area_effect_cloud") {
        c.insert("potion_duration_scale", Nbt::Float(0.25));
    }
    Ok(())
}
