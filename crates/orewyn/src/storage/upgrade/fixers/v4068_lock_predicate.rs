//! 1.21.2: a lock is an item predicate, not the key's name.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4068, "lock predicates")
};

/// The predicate for a lock that was a name; `None` drops the lock.
fn predicate(lock: &Nbt) -> Option<Nbt> {
    let name = lock.as_str().filter(|n| !n.is_empty())?;
    let name = name.replace('\\', "\\\\").replace('"', "\\\"");
    let custom = compound([("minecraft:custom_name", text_tag(format!("\"{name}\"")))]);
    Some(compound([("components", custom)]))
}

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if let Some(lock) = c.remove("Lock")
        && let Some(predicate) = predicate(&lock)
    {
        c.insert("lock", predicate);
    }
    child(c, "components", lock_component)
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn lock_component(m: &mut NbtCompound) -> Result<(), FixError> {
    if let Some(lock) = m.remove("minecraft:lock")
        && let Some(predicate) = predicate(&lock)
    {
        m.insert("minecraft:lock", predicate);
    }
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", lock_component)
}
