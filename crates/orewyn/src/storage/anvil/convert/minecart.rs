//! The minecarts in the entity list of a chunk, which travels under [`ENTITIES_KEY`].

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::SavedCart;

use super::bad;
use crate::storage::anvil::ENTITIES_KEY;
use crate::storage::anvil::entity::Entity;
use crate::storage::anvil::error::AnvilError;

const ID: &str = "minecraft:minecart";
const FLIPPED: &str = "FlippedRotation";

/// Takes the minecarts out of the entity list. A cart with riders stays where it is, so that
/// nothing of them is lost.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedCart>> {
    let Some(Nbt::List(list)) = chunk.get(ENTITIES_KEY) else {
        return None;
    };
    let mut carts = Vec::new();
    let mut others = Vec::new();
    for item in list.items() {
        match item.as_compound().and_then(cart) {
            Some(c) => carts.push(c),
            None => others.push(item.clone()),
        }
    }
    if carts.is_empty() {
        return None;
    }
    // A subset of a list of compounds is one too.
    chunk.insert(ENTITIES_KEY, Nbt::List(NbtList::new(others).ok()?));
    Some(carts)
}

fn cart(nbt: &NbtCompound) -> Option<SavedCart> {
    let entity = Entity::decode(nbt);
    if entity.id.as_deref() != Some(ID) || !entity.passengers.is_empty() {
        return None;
    }
    Some(SavedCart {
        position: entity.base.pos?,
        motion: entity.base.motion.unwrap_or_default(),
        rotation: entity.base.rotation.unwrap_or_default(),
        flipped: matches!(entity.extra.get(FLIPPED), Some(Nbt::Byte(1))),
        nbt: encode_to_vec(&entity.encode()),
    })
}

/// Puts the minecarts back into the entity list.
pub(super) fn write(
    carts: Option<&[SavedCart]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    let Some(carts) = carts else {
        return Ok(());
    };
    let mut items = match out.get(ENTITIES_KEY) {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    for cart in carts {
        items.push(Nbt::Compound(compound(cart, what)?));
    }
    let list = NbtList::new(items).map_err(|e| bad(what, e.to_string()))?;
    out.insert(ENTITIES_KEY, Nbt::List(list));
    Ok(())
}

fn compound(cart: &SavedCart, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = if cart.nbt.is_empty() {
        Entity::default()
    } else {
        let mut input = cart.nbt.as_slice();
        let nbt = NbtCompound::decode_stored(&mut input)
            .map_err(|e| bad(what, format!("a minecart: {e}")))?;
        Entity::decode(&nbt)
    };
    entity.id = Some(ID.to_owned());
    entity.base.pos = Some(cart.position);
    entity.base.motion = Some(cart.motion);
    entity.base.rotation = Some(cart.rotation);
    entity
        .extra
        .insert(FLIPPED, Nbt::Byte(i8::from(cart.flipped)));
    Ok(entity.encode())
}
