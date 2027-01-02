//! The minecarts in the entity list of a chunk.

use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::{CartKind, SavedCart};

use super::entities::compound::{passengers, riders};
use super::entity_list;
use crate::entity::Entity;
use crate::error::AnvilError;

const FLIPPED: &str = "FlippedRotation";
const ENABLED: &str = "Enabled";
const FUEL: &str = "Fuel";
const PUSH_X: &str = "PushX";
const PUSH_Z: &str = "PushZ";
const FUSE: &str = "fuse";
const EXPLOSION_POWER: &str = "explosion_power";
const EXPLOSION_SPEED: &str = "explosion_speed_factor";

/// Takes the minecarts out of the entity list, each with its riders.
pub(super) fn read(chunk: &mut NbtCompound) -> Option<Vec<SavedCart>> {
    entity_list::take(chunk, cart)
}

pub(crate) fn cart(nbt: &NbtCompound) -> Option<SavedCart> {
    let mut entity = Entity::decode(nbt);
    let kind = CartKind::of(entity.id.as_deref()?)?;
    // One with a rider that cannot be read stays where it is, so that nothing is lost.
    let riders = riders(nbt)?;
    entity.passengers.clear();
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
            push: [number(PUSH_X), 0.0, number(PUSH_Z)].into(),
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
        other @ (CartKind::Plain | CartKind::Chest | CartKind::Command | CartKind::Spawner) => {
            other
        }
    };
    Some(SavedCart {
        kind,
        position: entity.base.pos?.into(),
        motion: entity.base.motion.unwrap_or_default().into(),
        rotation: entity.base.rotation.unwrap_or_default().into(),
        flipped: matches!(entity.extra.get(FLIPPED), Some(Nbt::Byte(1))),
        nbt: encode_to_vec(&entity.encode()),
        riders,
    })
}

/// The cart `new`, which the running world made, with the keys of `data` on it. Where and
/// which it is stays.
pub(crate) fn cart_with(new: &SavedCart, data: &NbtCompound) -> Option<SavedCart> {
    let mut entity = compound(new, "a minecart").ok()?;
    for (key, value) in data.iter() {
        if !matches!(
            key,
            "id" | "UUID" | "Pos" | "Motion" | "Rotation" | "Passengers"
        ) {
            entity.insert(key.to_owned(), value.clone());
        }
    }
    cart(&entity)
}

/// Puts the minecarts back into the entity list.
pub(super) fn write(
    carts: Option<&[SavedCart]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    entity_list::append(carts, out, what, |cart| compound(cart, what))
}

pub(crate) fn compound(cart: &SavedCart, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = entity_list::loaded(&cart.nbt, what, "a minecart")?;
    entity.id = Some(cart.kind.id().to_owned());
    entity.base.pos = Some(cart.position.into());
    entity.base.motion = Some(cart.motion.into());
    entity.base.rotation = Some(cart.rotation.into());
    entity.passengers = passengers(&cart.riders, what)?;
    entity
        .extra
        .insert(FLIPPED, Nbt::Byte(i8::from(cart.flipped)));
    match cart.kind {
        CartKind::Hopper { enabled } => {
            entity.extra.insert(ENABLED, Nbt::Byte(i8::from(enabled)));
        }
        CartKind::Furnace { fuel, push } => {
            entity.extra.insert(FUEL, Nbt::Short(fuel));
            entity.extra.insert(PUSH_X, Nbt::Double(push.x));
            entity.extra.insert(PUSH_Z, Nbt::Double(push.z));
        }
        CartKind::Tnt { fuse, fall, .. } => {
            entity.extra.insert(FUSE, Nbt::Int(i32::from(fuse)));
            entity.base.fall_distance = Some(fall);
        }
        CartKind::Plain | CartKind::Chest | CartKind::Command | CartKind::Spawner => {}
    }
    Ok(entity.encode())
}
