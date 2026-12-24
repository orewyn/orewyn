//! 1.20.2: repairs the filtered sign text that the 1.20 sign conversion wrote.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::text::EMPTY;
use crate::storage::upgrade::block_entities::util::{flag_at, list, list_at, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    ..Fixer::new(3564, "invalid filtered sign text")
};

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if !matches!(
        str_at(c, "id"),
        Some("minecraft:sign" | "minecraft:hanging_sign")
    ) {
        return Ok(());
    }
    // Set by the 1.20 conversion, whose filtered text is right.
    if flag_at(c, "_filtered_correct") == Some(true) {
        c.remove("_filtered_correct");
        return Ok(());
    }
    for side in ["front_text", "back_text"] {
        child(c, side, |text| {
            repair(text);
            Ok(())
        })?;
    }
    Ok(())
}

/// An empty filtered line means the plain line.
fn repair(text: &mut NbtCompound) {
    let Some(filtered) = list_at(text, "filtered_messages") else {
        return;
    };
    let empty = text_tag(EMPTY);
    let messages = list_at(text, "messages").unwrap_or_default();
    let repaired: Vec<Nbt> = filtered
        .iter()
        .enumerate()
        .map(|(i, line)| {
            if *line == empty {
                messages.get(i).unwrap_or(&empty).clone()
            } else {
                line.clone()
            }
        })
        .collect();
    if repaired == messages {
        text.remove("filtered_messages");
    } else {
        text.insert("filtered_messages", list(repaired));
    }
}
