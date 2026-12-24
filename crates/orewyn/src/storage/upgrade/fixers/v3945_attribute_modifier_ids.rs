//! 1.21: attribute modifiers have an id instead of a UUID and a name; jukeboxes count
//! the ticks of the song.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{list, list_at, number, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

mod entity;
mod ids;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(jukebox),
    item: Some(item),
    entity: Some(entity),
    ..Fixer::new(3945, "attribute modifier ids and jukebox ticks")
};

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn jukebox(c: &mut NbtCompound) -> Result<(), FixError> {
    if str_at(c, "id") != Some("minecraft:jukebox") {
        return Ok(());
    }
    let long = |tag: Option<Nbt>| tag.as_ref().and_then(number).unwrap_or(0);
    c.remove("IsPlaying");
    let ticks = long(c.remove("TickCount")).wrapping_sub(long(c.remove("RecordStartTick")));
    if ticks > 0 {
        c.insert("ticks_since_song_started", Nbt::Long(ticks));
    }
    Ok(())
}

use entity::entity;

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        child(m, "minecraft:attribute_modifiers", |a| {
            modifiers(a);
            Ok(())
        })
    })
}

/// Gives each modifier its id; modifiers known by name add up under one id.
fn modifiers(c: &mut NbtCompound) {
    let Some(old) = list_at(c, "modifiers") else {
        return;
    };
    let mut out: Vec<(String, NbtCompound)> = Vec::new();
    for modifier in old.iter().filter_map(Nbt::as_compound) {
        let mut modifier = modifier.clone();
        let uuid = match modifier.remove("uuid") {
            Some(Nbt::IntArray(a)) => ids::uuid(&a),
            _ => None,
        };
        let name = str_at(&modifier, "name").map(ToOwned::to_owned);
        modifier.remove("name");
        let by_uuid = uuid.as_deref().and_then(ids::by_uuid);
        let by_name = name.as_deref().and_then(ids::by_name);
        let id = match (by_uuid, by_name) {
            (Some(id), _) | (None, Some(id)) => format!("minecraft:{id}"),
            (None, None) => format!("minecraft:{}", uuid.as_deref().unwrap_or("unknown")),
        };
        let same = out.iter_mut().find(|(k, _)| *k == id);
        match same {
            Some((_, first)) if by_uuid.is_none() && by_name.is_some() => {
                let amount = |m: &NbtCompound| match m.get("amount") {
                    Some(Nbt::Double(v)) => *v,
                    _ => 0.0,
                };
                let sum = amount(first) + amount(&modifier);
                first.insert("amount", Nbt::Double(sum));
            }
            Some((_, first)) => {
                modifier.insert("id", text_tag(id));
                *first = modifier;
            }
            None => {
                modifier.insert("id", text_tag(id.clone()));
                out.push((id, modifier));
            }
        }
    }
    let out = out.into_iter().map(|(_, m)| Nbt::Compound(m));
    c.insert("modifiers", list(out.collect()));
}
