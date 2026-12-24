//! A decorated pot's sides are named, not listed.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, list_at, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4996, "named pot decorations")
};

/// `[back, left, right, front]` as a map; a missing side is a brick.
fn unpack(list: &[Nbt]) -> Nbt {
    let sides = ["back", "left", "right", "front"];
    compound(sides.iter().enumerate().map(|(i, side)| {
        let name = list.get(i).and_then(Nbt::as_str);
        let name = name.unwrap_or("minecraft:brick");
        (*side, compound([("id", text_tag(name))]))
    }))
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") == Some("minecraft:decorated_pot") {
        let sides = unpack(list_at(c, "sherds").unwrap_or_default());
        c.insert("sherds", sides);
    }
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        if let Some(sides) = list_at(m, "minecraft:pot_decorations") {
            let sides = unpack(sides);
            m.insert("minecraft:pot_decorations", sides);
        }
        Ok(())
    })
}
