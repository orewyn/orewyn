//! The fields of vanilla's projectiles, and in the `orewyn` compound what vanilla reads off
//! the weapon instead.
//!
//! `ponytail:` no `weapon` is kept, so vanilla gives an arrow of Orewyn no Punch, and no
//! `inBlockState`. Upgrade path: keep the weapon stack and the block with the shot.

use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::{SavedArrow, SavedRocket, SavedShot};

use super::MARK;
use super::compound::stored;
use crate::error::AnvilError;

/// The key in the mark of what is saved of a shot.
const SHOT: &str = "shot";
/// Vanilla's ticks of fire of a flame arrow.
const FLAME: i16 = 2000;
/// The values of vanilla's `pickup`.
const ALLOWED: i8 = 1;
const CREATIVE_ONLY: i8 = 2;

const ROCKET: &str = "firework_rocket";
const ARROWS: [&str; 3] = ["arrow", "spectral_arrow", "trident"];
const THROWN: [&str; 13] = [
    "snowball",
    "ice_ball",
    "egg",
    "ender_pearl",
    "splash_potion",
    "lingering_potion",
    "experience_bottle",
    "wind_charge",
    "breeze_wind_charge",
    "llama_spit",
    "fireball",
    "wither_skull",
    "dragon_fireball",
];

fn flag(c: &NbtCompound, key: &str) -> bool {
    matches!(c.get(key), Some(Nbt::Byte(1)))
}

fn byte(c: &NbtCompound, key: &str) -> u8 {
    match c.get(key) {
        Some(Nbt::Byte(v)) => v.cast_unsigned(),
        _ => 0,
    }
}

fn short(c: &NbtCompound, key: &str) -> i16 {
    match c.get(key) {
        Some(Nbt::Short(v)) => *v,
        _ => 0,
    }
}

fn stack(c: &NbtCompound, key: &str) -> Vec<u8> {
    let found = c.get(key).and_then(Nbt::as_compound);
    found.map(encode_to_vec).unwrap_or_default()
}

fn int(c: &NbtCompound, key: &str) -> u32 {
    match c.get(key) {
        Some(Nbt::Int(v)) => u32::try_from(*v).unwrap_or_default(),
        _ => 0,
    }
}

/// The key of the stack that a projectile shows.
fn item_key(arrow: bool, rocket: bool) -> &'static str {
    match (arrow, rocket) {
        (true, _) => "item",
        (_, true) => "FireworksItem",
        _ => "Item",
    }
}

pub(super) fn owner(c: &NbtCompound) -> Option<[u8; 16]> {
    let Some(Nbt::IntArray(ints)) = c.get("Owner") else {
        return None;
    };
    let ints: [i32; 4] = ints.as_slice().try_into().ok()?;
    let mut uuid = [0; 16];
    for (out, part) in uuid.as_chunks_mut::<4>().0.iter_mut().zip(ints) {
        *out = part.to_be_bytes();
    }
    Some(uuid)
}

/// A UUID as vanilla's int array.
pub(super) fn uuid_ints(uuid: [u8; 16]) -> Nbt {
    let ints = uuid.as_chunks::<4>().0.iter();
    Nbt::IntArray(ints.map(|p| i32::from_be_bytes(*p)).collect())
}

/// What an entity of `id` keeps as a projectile. One that Orewyn wrote is one only if it
/// said so: a command may have made an arrow that stands still.
pub(super) fn read(id: &str, nbt: &NbtCompound) -> Option<SavedShot> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let arrow = ARROWS.contains(&name);
    let rocket = name == ROCKET;
    if !arrow && !rocket && !THROWN.contains(&name) && name != "small_fireball" {
        return None;
    }
    let mark = nbt.get(MARK).and_then(Nbt::as_compound);
    let ours = match mark {
        Some(mark) => Some(mark.get(SHOT).and_then(Nbt::as_compound)?),
        None => None,
    };
    Some(SavedShot {
        owner: owner(nbt),
        left_owner: flag(nbt, "LeftOwner"),
        item: stack(nbt, item_key(arrow, rocket)),
        dangerous: flag(nbt, "dangerous"),
        arrow: arrow.then(|| read_arrow(nbt, ours)),
        rocket: rocket.then(|| SavedRocket {
            life: int(nbt, "Life"),
            lifetime: int(nbt, "LifeTime"),
            angled: flag(nbt, "ShotAtAngle"),
        }),
    })
}

fn read_arrow(nbt: &NbtCompound, ours: Option<&NbtCompound>) -> SavedArrow {
    let none = NbtCompound::new();
    let ours = ours.unwrap_or(&none);
    let damage = match nbt.get("damage") {
        Some(Nbt::Double(v)) if v.is_finite() => *v,
        _ => 2.0,
    };
    let knockback = match ours.get("knockback") {
        Some(Nbt::Float(v)) if v.is_finite() => *v,
        _ => 0.0,
    };
    let sound = nbt.get("SoundEvent").and_then(Nbt::as_str);
    SavedArrow {
        in_ground: flag(nbt, "inGround"),
        life: u16::try_from(short(nbt, "life")).unwrap_or_default(),
        shake: byte(nbt, "shake"),
        pickup: byte(nbt, "pickup") == ALLOWED.cast_unsigned(),
        damage,
        critical: flag(nbt, "crit"),
        pierce: byte(nbt, "PierceLevel"),
        spent: flag(nbt, "DealtDamage"),
        burning: short(nbt, "Fire") > 0,
        crossbow: sound.is_some_and(|s| s.contains("crossbow")),
        weapon: stack(nbt, "weapon"),
        knockback,
        channeling: flag(ours, "channeling"),
        loyalty: byte(ours, "loyalty"),
    }
}

/// Writes a shot into the compound of its entity and into the mark.
pub(super) fn write(
    shot: &SavedShot,
    out: &mut NbtCompound,
    mark: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    let bit = |v: bool| Nbt::Byte(i8::from(v));
    out.insert("HasBeenShot", bit(true));
    out.insert("LeftOwner", bit(shot.left_owner));
    if let Some(uuid) = shot.owner {
        out.insert("Owner", uuid_ints(uuid));
    }
    if shot.dangerous {
        out.insert("dangerous", bit(true));
    }
    let mut ours = NbtCompound::new();
    let key = item_key(shot.arrow.is_some(), shot.rocket.is_some());
    if !shot.item.is_empty() {
        out.insert(key, Nbt::Compound(stored(&shot.item, what)?));
    }
    if let Some(arrow) = &shot.arrow {
        let pickup = if arrow.pickup { ALLOWED } else { CREATIVE_ONLY };
        out.insert("inGround", bit(arrow.in_ground));
        let life = i16::try_from(arrow.life).unwrap_or(i16::MAX);
        out.insert("life", Nbt::Short(life));
        out.insert("shake", Nbt::Byte(arrow.shake.cast_signed()));
        out.insert("pickup", Nbt::Byte(pickup));
        out.insert("damage", Nbt::Double(arrow.damage));
        out.insert("crit", bit(arrow.critical));
        out.insert("PierceLevel", Nbt::Byte(arrow.pierce.cast_signed()));
        out.insert("DealtDamage", bit(arrow.spent));
        if arrow.burning {
            out.insert("Fire", Nbt::Short(FLAME));
        } else if out.get("Fire").is_some() {
            out.insert("Fire", Nbt::Short(0));
        }
        // What it gave is in `damage` and the mark now; vanilla would add its Power again.
        out.remove("weapon");
        if arrow.crossbow {
            let sound = "minecraft:item.crossbow.hit";
            out.insert("SoundEvent", Nbt::String(sound.into()));
        }
        ours.insert("knockback", Nbt::Float(arrow.knockback));
        ours.insert("channeling", bit(arrow.channeling));
        ours.insert("loyalty", Nbt::Byte(arrow.loyalty.cast_signed()));
    }
    if let Some(rocket) = shot.rocket {
        let int = |v: u32| Nbt::Int(i32::try_from(v).unwrap_or(i32::MAX));
        out.insert("Life", int(rocket.life));
        out.insert("LifeTime", int(rocket.lifetime));
        out.insert("ShotAtAngle", bit(rocket.angled));
    }
    mark.insert(SHOT, Nbt::Compound(ours));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_that_was_put_out_loses_its_fire_and_its_weapon() {
        let mut out = NbtCompound::new()
            .with("Fire", Nbt::Short(FLAME))
            .with("weapon", Nbt::Compound(NbtCompound::new()));
        let shot = SavedShot {
            arrow: Some(SavedArrow::default()),
            ..SavedShot::default()
        };
        let mut mark = NbtCompound::new();
        assert!(write(&shot, &mut out, &mut mark, "test").is_ok());
        assert_eq!(out.get("Fire"), Some(&Nbt::Short(0)));
        assert_eq!(out.get("weapon"), None);
    }

    #[test]
    fn a_blue_wither_skull_stays_blue() {
        let blue = SavedShot {
            dangerous: true,
            ..SavedShot::default()
        };
        let (mut out, mut mark) = (NbtCompound::new(), NbtCompound::new());
        assert!(write(&blue, &mut out, &mut mark, "test").is_ok());
        let nbt = out.with(MARK, Nbt::Compound(mark));
        let read = read("minecraft:wither_skull", &nbt);
        assert_eq!(read, Some(blue));
    }
}
