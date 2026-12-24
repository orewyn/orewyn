//! An entity's `Attributes` take the new field names, then their modifiers their ids.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::util::{
    int_at, list_at, rename_key, str_at, text_tag,
};
use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::each;

pub(super) fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    rename_key(c, "Attributes", "attributes");
    if list_at(c, "attributes").is_none() {
        return Ok(());
    }
    each(c, "attributes", |attribute| {
        rename_key(attribute, "Name", "id");
        rename_key(attribute, "Base", "base");
        rename_key(attribute, "Modifiers", "modifiers");
        each(attribute, "modifiers", modifier)?;
        super::modifiers(attribute);
        Ok(())
    })
}

#[expect(clippy::unnecessary_wraps, reason = "a walker callback")]
fn modifier(c: &mut NbtCompound) -> Result<(), FixError> {
    rename_key(c, "UUID", "uuid");
    rename_key(c, "Name", "name");
    rename_key(c, "Amount", "amount");
    if c.get("Operation").is_some() && str_at(c, "Operation").is_none() {
        let name = match int_at(c, "Operation").unwrap_or(0) {
            0 => "add_value",
            1 => "add_multiplied_base",
            2 => "add_multiplied_total",
            _ => "invalid",
        };
        c.remove("Operation");
        c.insert("operation", text_tag(name));
    }
    Ok(())
}
