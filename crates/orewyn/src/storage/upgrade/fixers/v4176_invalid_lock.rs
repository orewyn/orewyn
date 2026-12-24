//! 1.21.4: drops the lock that the 1.21.2 conversion made from an empty key name.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{compound_at, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4176, "invalid locks")
};

fn is_broken(c: &NbtCompound, key: &str) -> bool {
    let only = |c: &NbtCompound| c.iter().count() == 1;
    let Some(lock) = compound_at(c, key) else {
        return false;
    };
    only(lock)
        && compound_at(lock, "components").is_some_and(|parts| {
            only(parts) && str_at(parts, "minecraft:custom_name") == Some("\"\"")
        })
}

fn drop_broken(c: &mut NbtCompound, key: &str) {
    if is_broken(c, key) {
        c.remove(key);
    }
}

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    drop_broken(c, "lock");
    child(c, "components", |m| {
        drop_broken(m, "minecraft:lock");
        Ok(())
    })
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        drop_broken(m, "minecraft:lock");
        Ok(())
    })
}
