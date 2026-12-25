//! The minecarts in the entity list of a chunk, which travels under [`ENTITIES_KEY`].

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::{CartKind, SavedCart};

use super::bad;
use crate::storage::anvil::ENTITIES_KEY;
use crate::storage::anvil::entity::Entity;
use crate::storage::anvil::error::AnvilError;

const FLIPPED: &str = "FlippedRotation";
const ENABLED: &str = "Enabled";
const FUEL: &str = "Fuel";
const PUSH_X: &str = "PushX";
const PUSH_Z: &str = "PushZ";
const FUSE: &str = "fuse";
const EXPLOSION_POWER: &str = "explosion_power";
const EXPLOSION_SPEED: &str = "explosion_speed_factor";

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

pub(super) fn cart(nbt: &NbtCompound) -> Option<SavedCart> {
    let entity = Entity::decode(nbt);
    let kind = CartKind::of(entity.id.as_deref()?)?;
    if !entity.passengers.is_empty() {
        return None;
    }
    let number = |key| match entity.extra.get(key) {
        Some(Nbt::Double(v)) => *v,
        _ => 0.0,
    };
    // Vanilla keeps both within these.
    let float = |key, without| match entity.extra.get(key) {
        Some(Nbt::Float(v)) => v.clamp(0.0, 128.0),
        _ => without,
    };
    let kind = match kind {
        CartKind::Hopper { .. } => CartKind::Hopper {
            enabled: !matches!(entity.extra.get(ENABLED), Some(Nbt::Byte(0))),
        },
        CartKind::Furnace { .. } => CartKind::Furnace {
            fuel: match entity.extra.get(FUEL) {
                Some(Nbt::Short(v)) => *v,
                _ => 0,
            },
            push: [number(PUSH_X), 0.0, number(PUSH_Z)],
        },
        CartKind::Tnt { .. } => CartKind::Tnt {
            fuse: match entity.extra.get(FUSE) {
                Some(Nbt::Int(v)) => i16::try_from(*v).unwrap_or(-1),
                _ => -1,
            },
            power: float(EXPLOSION_POWER, 4.0),
            speed: float(EXPLOSION_SPEED, 1.0),
            fall: entity.base.fall_distance.unwrap_or_default(),
        },
        other @ (CartKind::Plain | CartKind::Chest) => other,
    };
    Some(SavedCart {
        kind,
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

pub(super) fn compound(cart: &SavedCart, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = if cart.nbt.is_empty() {
        Entity::default()
    } else {
        let mut input = cart.nbt.as_slice();
        let nbt = NbtCompound::decode_stored(&mut input)
            .map_err(|e| bad(what, format!("a minecart: {e}")))?;
        Entity::decode(&nbt)
    };
    entity.id = Some(cart.kind.id().to_owned());
    entity.base.pos = Some(cart.position);
    entity.base.motion = Some(cart.motion);
    entity.base.rotation = Some(cart.rotation);
    entity
        .extra
        .insert(FLIPPED, Nbt::Byte(i8::from(cart.flipped)));
    match cart.kind {
        CartKind::Hopper { enabled } => {
            entity.extra.insert(ENABLED, Nbt::Byte(i8::from(enabled)));
        }
        CartKind::Furnace { fuel, push } => {
            entity.extra.insert(FUEL, Nbt::Short(fuel));
            entity.extra.insert(PUSH_X, Nbt::Double(push[0]));
            entity.extra.insert(PUSH_Z, Nbt::Double(push[2]));
        }
        CartKind::Tnt { fuse, fall, .. } => {
            entity.extra.insert(FUSE, Nbt::Int(i32::from(fuse)));
            entity.base.fall_distance = Some(fall);
        }
        CartKind::Plain | CartKind::Chest => {}
    }
    Ok(entity.encode())
}
