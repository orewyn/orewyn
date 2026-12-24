//! 1.20.5: skull owners become profiles; lodestone targets become trackers.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    compound, compound_at, list, list_at, str_at, text_tag,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(3820, "player head profiles")
};

/// Vanilla's rule for a player name: at most 16 printable ASCII characters.
fn is_name(name: &str) -> bool {
    name.len() <= 16 && name.bytes().all(|b| b > 32 && b < 127)
}

/// A `SkullOwner`, a name or a game profile, as a profile component.
pub(crate) fn profile(owner: &Nbt) -> Nbt {
    let mut out = NbtCompound::new();
    match owner {
        Nbt::String(name) if is_name(name) => out.insert("name", text_tag(name.clone())),
        Nbt::Compound(owner) => {
            if let Some(name) = str_at(owner, "Name")
                && is_name(name)
            {
                out.insert("name", text_tag(name));
            }
            if let Some(id) = owner.get("Id") {
                out.insert("id", id.clone());
            }
            if let Some(properties) = properties(owner) {
                out.insert("properties", properties);
            }
        }
        _ => {}
    }
    Nbt::Compound(out)
}

/// `{key: [{Value, Signature}]}` as `[{name, value, signature}]`.
fn properties(owner: &NbtCompound) -> Option<Nbt> {
    let by_name = compound_at(owner, "Properties")?;
    let mut out = Vec::new();
    for (name, _) in by_name.iter() {
        for entry in list_at(by_name, name).unwrap_or_default() {
            let Some(entry) = entry.as_compound() else {
                continue;
            };
            let value = str_at(entry, "Value").unwrap_or("");
            let mut property = NbtCompound::new()
                .with("name", text_tag(name))
                .with("value", text_tag(value));
            if let Some(signature) = str_at(entry, "Signature") {
                property.insert("signature", text_tag(signature));
            }
            out.push(Nbt::Compound(property));
        }
    }
    (by_name.iter().next().is_some()).then(|| list(out))
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:skull") {
        return Ok(());
    }
    let owner = c.remove("SkullOwner");
    let extra = c.remove("ExtraType");
    if let Some(owner) = owner.or(extra) {
        c.insert("profile", profile(&owner));
    }
    Ok(())
}

/// Lodestone components that the 1.20.5 snapshots wrote.
fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        if let Some(Nbt::Compound(mut old)) = m.remove("minecraft:lodestone_target") {
            let pos = old.remove("pos");
            let dimension = old.remove("dimension");
            if let (Some(pos), Some(dimension)) = (pos, dimension) {
                let target = compound([("pos", pos), ("dimension", dimension)]);
                old.insert("target", target);
            }
            m.insert("minecraft:lodestone_tracker", Nbt::Compound(old));
        }
        Ok(())
    })
}
