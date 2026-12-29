//! What a mannequin shows of its saved data, as `Mannequin` of vanilla 26.4.1 reads it.
//!
//! Every value is sent, also a default one: a value that a change takes out of the data goes
//! back to what vanilla reads for a missing key.

use super::{name, set};
use crate::model::appearance::{POSES, Packed};
use crate::model::{MetadataValue, Pose, Text};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

const POSE: u8 = 6;
const MAIN_HAND: u8 = 15;
const LAYERS: u8 = 16;
const PROFILE: u8 = 17;
const IMMOVABLE: u8 = 18;
const DESCRIPTION: u8 = 19;

/// The names of the parts of a skin, in the order of their bits.
const PARTS: [&str; 7] = [
    "cape",
    "jacket",
    "left_sleeve",
    "right_sleeve",
    "left_pants_leg",
    "right_pants_leg",
    "hat",
];

pub(super) fn show(c: &NbtCompound, out: &mut Packed) {
    let pose = c.get("pose").and_then(Nbt::as_str).and_then(pose);
    out.value(POSE, MetadataValue::Pose(pose.unwrap_or_default()));
    let right = c.get("main_hand").and_then(Nbt::as_str) != Some("left");
    out.value(MAIN_HAND, MetadataValue::RightHanded(right));
    out.value(LAYERS, MetadataValue::Byte(layers(c.get("hidden_layers"))));
    let profile = encode_to_vec(&profile(c.get("profile")));
    out.value(PROFILE, MetadataValue::Profile(profile.into()));
    out.value(IMMOVABLE, MetadataValue::Bool(set(c, "immovable")));
    out.value(DESCRIPTION, description(c));
}

/// The pose of a name, if a mannequin can have it.
fn pose(name: &str) -> Option<Pose> {
    let allowed = [
        Pose::Standing,
        Pose::Crouching,
        Pose::Swimming,
        Pose::FallFlying,
        Pose::Sleeping,
    ];
    let (_, pose) = POSES.iter().find(|(n, _)| *n == name)?;
    allowed.contains(pose).then_some(*pose)
}

/// The shown parts: all but those that the list hides. A list that names another part is
/// not read, which hides nothing.
fn layers(hidden: Option<&Nbt>) -> i8 {
    let Some(Nbt::List(list)) = hidden else {
        return 0x7f;
    };
    let bits = list.items().iter().try_fold(0_u8, |bits, part| {
        let part = part.as_str()?;
        let at = PARTS.iter().position(|p| *p == part)?;
        Some(bits | 1 << at)
    });
    (0x7f & !bits.unwrap_or(0)).cast_signed()
}

/// The profile as a compound: a world may hold a name alone.
fn profile(stored: Option<&Nbt>) -> NbtCompound {
    match stored {
        Some(Nbt::String(name)) => NbtCompound::new().with("name", Nbt::String(name.clone())),
        Some(Nbt::Compound(profile)) => profile.clone(),
        _ => NbtCompound::new(),
    }
}

/// The line below the name: what the data says, "NPC" without one, or none when hidden.
fn description(c: &NbtCompound) -> MetadataValue {
    if set(c, "hide_description") {
        return MetadataValue::NoText;
    }
    let own = c.get("description").and_then(name::text);
    let default = || Text::translated("entity.minecraft.mannequin.label");
    MetadataValue::OptionalText(own.unwrap_or_else(default))
}
