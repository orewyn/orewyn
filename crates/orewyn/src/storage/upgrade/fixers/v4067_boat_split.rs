//! 4067: each wood has its own boat and chest boat entity.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{is_id, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(4067, "boat types")
};

/// The woods of 1.21.1; an unknown one is oak.
const WOODS: &str = "oak spruce birch jungle acacia cherry dark_oak mangrove bamboo";

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    let chest = is_id(c, "minecraft:chest_boat");
    if !chest && !is_id(c, "minecraft:boat") {
        return Ok(());
    }
    let wood = str_at(c, "Type")
        .filter(|wood| WOODS.split_whitespace().any(|known| known == *wood))
        .unwrap_or("oak");
    let kind = match (wood, chest) {
        ("bamboo", false) => "raft",
        ("bamboo", true) => "chest_raft",
        (_, false) => "boat",
        (_, true) => "chest_boat",
    };
    let id = format!("minecraft:{wood}_{kind}");
    c.remove("Type");
    c.insert("id", text_tag(id));
    Ok(())
}
