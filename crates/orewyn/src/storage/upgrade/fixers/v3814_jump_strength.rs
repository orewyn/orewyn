//! 3814: the attribute `horse.jump_strength` is now `generic.jump_strength`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::rename_at;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, each};

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    entity: Some(entity),
    ..Fixer::new(3814, "jump strength attribute")
};

const TABLE: &[(&str, &str)] = &[(
    "minecraft:horse.jump_strength",
    "minecraft:generic.jump_strength",
)];

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    each(c, "Attributes", |a| {
        rename_at(a, "Name", TABLE);
        Ok(())
    })
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "tag", |tag| {
        each(tag, "AttributeModifiers", |m| {
            rename_at(m, "AttributeName", TABLE);
            Ok(())
        })
    })
}
