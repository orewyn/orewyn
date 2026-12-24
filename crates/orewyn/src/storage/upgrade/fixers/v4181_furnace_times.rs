//! 1.21.4: furnace timers are renamed.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{rename_key, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    ..Fixer::new(4181, "furnace burn times")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if !matches!(
        str_at(c, "id"),
        Some("minecraft:furnace" | "minecraft:smoker" | "minecraft:blast_furnace")
    ) {
        return Ok(());
    }
    rename_key(c, "CookTime", "cooking_time_spent");
    rename_key(c, "CookTimeTotal", "cooking_total_time");
    rename_key(c, "BurnTime", "lit_time_remaining");
    if let Some(remaining) = c.get("lit_time_remaining").cloned() {
        c.insert("lit_total_time", remaining);
    }
    Ok(())
}
