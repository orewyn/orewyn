//! The entity list of a chunk, which travels under [`ENTITIES_KEY`], one kind at a time.

use super::bad;
use crate::ENTITIES_KEY;
use crate::entity::Entity;
use crate::error::AnvilError;
use crate::wire::{Nbt, NbtCompound, NbtList};

/// Takes the entities that `one` reads out of the list. Every other one stays where it is.
pub(super) fn take<T>(
    chunk: &mut NbtCompound,
    mut one: impl FnMut(&NbtCompound) -> Option<T>,
) -> Option<Vec<T>> {
    let Some(Nbt::List(list)) = chunk.get(ENTITIES_KEY) else {
        return None;
    };
    let mut taken = Vec::new();
    let mut others = Vec::new();
    for item in list.items() {
        match item.as_compound().and_then(&mut one) {
            Some(found) => taken.push(found),
            None => others.push(item.clone()),
        }
    }
    if taken.is_empty() {
        return None;
    }
    // A subset of a list of compounds is one too.
    chunk.insert(ENTITIES_KEY, Nbt::List(NbtList::new(others).ok()?));
    Some(taken)
}

/// Puts `added` back into the list, each as `compound` writes it.
pub(super) fn append<T>(
    added: Option<&[T]>,
    out: &mut NbtCompound,
    what: &str,
    mut compound: impl FnMut(&T) -> Result<NbtCompound, AnvilError>,
) -> Result<(), AnvilError> {
    let Some(added) = added else {
        return Ok(());
    };
    let mut items = match out.get(ENTITIES_KEY) {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    for one in added {
        items.push(Nbt::Compound(compound(one)?));
    }
    let list = NbtList::new(items).map_err(|e| bad(what, e.to_string()))?;
    out.insert(ENTITIES_KEY, Nbt::List(list));
    Ok(())
}

/// The entity of the network NBT that a thing was read from; an empty one for a thing that
/// the running world made. `name` names the thing in an error.
pub(super) fn loaded(mut nbt: &[u8], what: &str, name: &str) -> Result<Entity, AnvilError> {
    if nbt.is_empty() {
        return Ok(Entity::default());
    }
    let nbt =
        NbtCompound::decode_stored(&mut nbt).map_err(|e| bad(what, format!("{name}: {e}")))?;
    Ok(Entity::decode(&nbt))
}
