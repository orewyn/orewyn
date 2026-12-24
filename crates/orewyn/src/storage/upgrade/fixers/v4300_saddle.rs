//! 4300: saddles are equipment.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    compound, compound_at, flag_at, is_id, text_tag,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4300, "saddle slot")
};

/// The mobs with a `SaddleItem`.
const WITH_ITEM: &str = "horse skeleton_horse zombie_horse donkey mule camel llama trader_llama";

/// A saddle always drops.
fn keep_saddle(c: &mut NbtCompound) {
    let mut chances = compound_at(c, "drop_chances").cloned().unwrap_or_default();
    chances.insert("saddle", Nbt::Float(2.0));
    c.insert("drop_chances", Nbt::Compound(chances));
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    let with_item = WITH_ITEM
        .split_whitespace()
        .any(|m| is_id(c, &format!("minecraft:{m}")));
    if with_item {
        if let Some(saddle) = c.remove("SaddleItem") {
            c.insert("saddle", saddle);
            keep_saddle(c);
        }
    } else if is_id(c, "minecraft:pig") || is_id(c, "minecraft:strider") {
        let saddled = flag_at(c, "Saddle") == Some(true);
        c.remove("Saddle");
        if saddled {
            let saddle = compound([("id", text_tag("minecraft:saddle")), ("count", Nbt::Int(1))]);
            c.insert("saddle", saddle);
            keep_saddle(c);
        }
    }
    Ok(())
}
