//! 1.20.5: the `sweeping` enchantment is renamed to `sweeping_edge`.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::rename_at;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::{child, each};

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(3803, "sweeping edge enchantment")
};

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    const TABLE: &[(&str, &str)] = &[("minecraft:sweeping", "minecraft:sweeping_edge")];
    child(c, "tag", |tag| {
        for key in ["Enchantments", "StoredEnchantments"] {
            each(tag, key, |e| {
                rename_at(e, "id", TABLE);
                Ok(())
            })?;
        }
        Ok(())
    })
}
