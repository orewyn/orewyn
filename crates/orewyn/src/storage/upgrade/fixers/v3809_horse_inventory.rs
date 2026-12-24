//! 3809: the slots of a chested llama, mule or donkey count from 0.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{int_at, is_id};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::each;

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3809, "chested horse slots")
};

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    let chested = ["llama", "trader_llama", "mule", "donkey"];
    if !chested.iter().any(|m| is_id(c, &format!("minecraft:{m}"))) {
        return Ok(());
    }
    each(c, "Items", |stack| {
        let slot = int_at(stack, "Slot").unwrap_or(2).wrapping_sub(2);
        // As Java's `(byte)` cast.
        let [low, ..] = slot.to_le_bytes();
        stack.insert("Slot", Nbt::Byte(i8::from_le_bytes([low])));
        Ok(())
    })
}
