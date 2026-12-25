//! The `charged_projectiles` component: what a loaded crossbow holds. It reads the first
//! projectile and how many are with it.

use crate::model::item::LoadedProjectile;
use crate::wire::{Encode, Nbt, NbtCompound, NbtList};

pub(super) const CHARGED: &str = "minecraft:charged_projectiles";
/// Marks a projectile that only a creative player picks up.
pub(super) const INTANGIBLE: &str = "minecraft:intangible_projectile";

fn decode(mut components: &[u8]) -> NbtCompound {
    if components.is_empty() {
        return NbtCompound::new();
    }
    NbtCompound::decode_stored(&mut components).unwrap_or_default()
}

/// What the components of a crossbow say that it is loaded with.
pub(super) fn loaded(components: &[u8]) -> Option<LoadedProjectile> {
    let components = decode(components);
    let Some(Nbt::List(list)) = components.get(CHARGED) else {
        return None;
    };
    let Some(Nbt::Compound(first)) = list.items().first() else {
        return None;
    };
    let own = match first.get("components") {
        Some(Nbt::Compound(c)) => stored(c),
        _ => Vec::new(),
    };
    let intangible = matches!(
        first.get("components"),
        Some(Nbt::Compound(c)) if c.get(INTANGIBLE).is_some()
    );
    Some(LoadedProjectile {
        name: first.get("id")?.as_str()?.to_owned(),
        intangible,
        extra: u8::try_from(list.items().len().saturating_sub(1)).unwrap_or(u8::MAX),
        components: own.into(),
    })
}

/// The components with `projectile` loaded, or with nothing loaded.
pub(super) fn load(components: &[u8], projectile: Option<&LoadedProjectile>) -> Vec<u8> {
    let mut all = NbtCompound::new();
    for (key, value) in decode(components).iter() {
        if key != CHARGED {
            all.insert(key, value.clone());
        }
    }
    if let Some(projectile) = projectile {
        let copy = |intangible: bool| {
            let mut item = NbtCompound::new();
            item.insert("id", Nbt::String(projectile.name.clone()));
            item.insert("count", Nbt::Int(1));
            let mut own = decode(&projectile.components);
            if intangible {
                own.insert(INTANGIBLE, Nbt::Compound(NbtCompound::new()));
            }
            if own.iter().next().is_some() {
                item.insert("components", Nbt::Compound(own));
            }
            Nbt::Compound(item)
        };
        let copies = (0..projectile.extra).map(|_| copy(true));
        let items = std::iter::once(copy(projectile.intangible)).chain(copies);
        let list = NbtList::new(items.collect()).unwrap_or_default();
        all.insert(CHARGED, Nbt::List(list));
    }
    stored(&all)
}

/// The bytes of components: none for no component.
fn stored(components: &NbtCompound) -> Vec<u8> {
    let mut bytes = Vec::new();
    if components.iter().next().is_some() {
        components.encode(&mut bytes);
    }
    bytes
}

/// The `flight_duration` of the `fireworks` component and how many stars it has. A rocket
/// without the component has the one of the item: a single charge of gunpowder.
pub(super) fn fireworks(components: &[u8]) -> (u8, usize) {
    let components = decode(components);
    let Some(Nbt::Compound(fireworks)) = components.get("minecraft:fireworks") else {
        return (1, 0);
    };
    let flight = match fireworks.get("flight_duration") {
        Some(&Nbt::Byte(v)) => u8::try_from(v).unwrap_or(0),
        Some(&Nbt::Int(v)) => u8::try_from(v).unwrap_or(0),
        _ => 0,
    };
    let stars = match fireworks.get("explosions") {
        Some(Nbt::List(list)) => list.items().len(),
        _ => 0,
    };
    (flight, stars)
}
