//! 1.19: the filtered copies of book and sign text go.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::str_at;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(sign),
    item: Some(book),
    ..Fixer::new(3097, "filtered book and sign text")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn sign(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") == Some("minecraft:sign") {
        for i in 1..=4 {
            c.remove(&format!("FilteredText{i}"));
        }
    }
    Ok(())
}

fn book(c: &mut NbtCompound) -> Result<(), FixError> {
    if !matches!(
        str_at(c, "id"),
        Some("minecraft:writable_book" | "minecraft:written_book")
    ) {
        return Ok(());
    }
    child(c, "tag", |tag| {
        tag.remove("filtered_title");
        tag.remove("filtered_pages");
        Ok(())
    })
}
