//! 1.21.5: old hover events get `contents`; style flags written as strings become
//! booleans.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::text;
use crate::storage::upgrade::block_entities::util::{bool_tag, rename_key, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4291, "hover events and style flags")
};

fn component(c: &mut NbtCompound) {
    for flag in [
        "bold",
        "italic",
        "underlined",
        "strikethrough",
        "obfuscated",
    ] {
        if let Some(Nbt::String(value)) = c.get(flag) {
            let value = value.eq_ignore_ascii_case("true");
            c.insert(flag, bool_tag(value));
        }
    }
    // ponytail: a hover event of another action with a `value` (pre-1.16 data) is
    // left as it is; vanilla makes a placeholder text of it.
    if let Some(Nbt::Compound(hover)) = c.get_mut("hoverEvent")
        && str_at(hover, "action") == Some("show_text")
    {
        rename_key(hover, "value", "contents");
    }
}

fn walk(tag: &mut Nbt) {
    text::each_component(tag, component);
}

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    text::block_entity(c, &mut walk)
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    text::item(c, &mut walk)
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
pub(crate) fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if let Some(name) = c.get_mut("CustomName") {
        walk(name);
    }
    Ok(())
}
