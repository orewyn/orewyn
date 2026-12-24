//! 4420: the particle of an area effect cloud is `custom_particle`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, rename_key};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4420, "area effect cloud particle")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if is_id(c, "minecraft:area_effect_cloud") {
        rename_key(c, "Particle", "custom_particle");
    }
    Ok(())
}
