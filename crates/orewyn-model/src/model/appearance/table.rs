//! Which keys each kind of entity has, and where each goes in its entity data.
//! The indices are those of vanilla 26.4.1.
//!
//! `ponytail:` a table in the source, like the entity sizes; a version
//! change means updating it. Upgrade path: a report of `cargo xtask extract-data`.

use orewyn_shared::world::tag::{Compound, Tag};

use crate::model::{Metadata, MetadataValue, VariantRegistry};

use super::names::{
    AGEABLE, CATS, CLIMATES, DYES, NAUTILUSES, PROFESSIONS, RABBITS, VILLAGER_TYPES, WOLVES,
};

/// What a key takes.
#[derive(Debug, Clone, Copy)]
pub enum Form {
    /// A yes or no that sets these bits.
    Flag(u8),
    /// A name, whose number is its place in the list, shifted left.
    Choice(&'static [&'static str], u8),
    /// A name with a number of its own.
    Numbered(&'static [(&'static str, i32)]),
    /// A whole number in a range.
    Int(i32, i32),
    /// The name of an entry of a registry.
    Variant(VariantRegistry, &'static [&'static str]),
}

/// How the value goes to the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    /// One byte.
    Byte,
    /// A variable-length integer.
    Int,
    /// A yes or no.
    Bool,
    /// The state of an armadillo, an enum of its own on the wire.
    ArmadilloState,
    /// What a copper golem does, an enum of its own on the wire.
    CopperGolemState,
    /// The stage of weathered copper, an enum of its own on the wire.
    WeatheringCopperState,
}

pub struct Row {
    pub index: u8,
    pub form: Form,
    pub out: Out,
}

const fn byte(index: u8, form: Form) -> Row {
    Row {
        index,
        form,
        out: Out::Byte,
    }
}

const fn int(index: u8, form: Form) -> Row {
    Row {
        index,
        form,
        out: Out::Int,
    }
}

const fn boolean(index: u8) -> Row {
    Row {
        index,
        form: Form::Flag(1),
        out: Out::Bool,
    }
}

/// A state whose names have an enum of their own on the wire.
const fn named(index: u8, names: &'static [&'static str], out: Out) -> Row {
    Row {
        index,
        form: Form::Choice(names, 0),
        out,
    }
}

const ARMADILLO_STATES: &[&str] = &["idle", "rolling", "scared", "unrolling"];
const COPPER_GOLEM_STATES: &[&str] = &[
    "idle",
    "getting_item",
    "getting_no_item",
    "dropping_item",
    "dropping_no_item",
];
const WEATHER_STATES: &[&str] = &["unaffected", "exposed", "weathered", "oxidized"];

fn variant(index: u8, registry: VariantRegistry, names: &'static [&'static str]) -> Row {
    byte(index, Form::Variant(registry, names))
}

/// The keys of the animals that a variant or a colour tells apart.
fn colours(kind: &str, key: &str) -> Option<Row> {
    use VariantRegistry as R;
    Some(match (kind, key) {
        ("cat", "variant") => variant(20, R::Cat, CATS),
        ("chicken", "variant") => variant(18, R::Chicken, CLIMATES),
        ("cow", "variant") => variant(18, R::Cow, CLIMATES),
        ("frog", "variant") => variant(18, R::Frog, CLIMATES),
        ("pig", "variant") => variant(19, R::Pig, CLIMATES),
        ("wolf", "variant") => variant(23, R::Wolf, WOLVES),
        ("zombie_nautilus", "variant") => variant(21, R::ZombieNautilus, NAUTILUSES),
        ("axolotl", "variant") => int(
            18,
            Form::Choice(&["lucy", "wild", "gold", "cyan", "blue"], 0),
        ),
        ("axolotl", "playing_dead") | ("strider", "cold") => boolean(19),
        ("fox", "variant") => int(18, Form::Choice(&["red", "snow"], 0)),
        ("horse", "color") => int(
            19,
            Form::Choice(
                &[
                    "white",
                    "creamy",
                    "chestnut",
                    "brown",
                    "black",
                    "gray",
                    "dark_brown",
                ],
                0,
            ),
        ),
        ("horse", "markings") => int(
            19,
            Form::Choice(
                &["none", "white", "white_field", "white_dots", "black_dots"],
                8,
            ),
        ),
        ("llama" | "trader_llama", "variant") => {
            int(21, Form::Choice(&["creamy", "white", "brown", "gray"], 0))
        }
        ("mooshroom", "variant") => int(18, Form::Choice(&["red", "brown"], 0)),
        ("parrot", "variant") => int(
            20,
            Form::Choice(&["red_blue", "blue", "green", "yellow_blue", "gray"], 0),
        ),
        ("rabbit", "variant") => int(18, Form::Numbered(RABBITS)),
        ("salmon", "variant") => int(17, Form::Choice(&["small", "medium", "large"], 0)),
        ("sheep" | "shulker", "color") => byte(18, Form::Choice(DYES, 0)),
        ("wolf", "collar_color") => int(21, Form::Choice(DYES, 0)),
        ("cat", "collar_color") => int(23, Form::Choice(DYES, 0)),
        _ => return None,
    })
}

/// What a panda does: its eat counter, which clients count on from 1, and its flags. Its
/// genes are data of the entity (`MainGene`, `HiddenGene`), which shows them.
fn panda(key: &str) -> Option<Row> {
    let flag = match key {
        "eating" => return Some(int(20, Form::Flag(1))),
        "sneezing" => 0x02,
        "rolling" => 0x04,
        "sitting" => 0x08,
        "on_back" => 0x10,
        _ => return None,
    };
    Some(byte(23, Form::Flag(flag)))
}

/// Where a key of a kind goes, and what it takes. A villager's keys are those
/// of [`villager`], and those of displays are those of `describe`.
#[must_use]
pub fn row(kind: &str, key: &str) -> Option<Row> {
    Some(match (kind, key) {
        ("piglin", "baby") | ("creeper", "charged") => boolean(17),
        // What charges an attack: a blaze burns, a ghast opens its mouth. A bat's one
        // flag, that it hangs, sits in the same place.
        ("blaze", "charged") | ("bat", "resting") => byte(16, Form::Flag(0x01)),
        (_, "baby") if AGEABLE.contains(&kind) => boolean(16),
        ("armadillo", "state") => named(18, ARMADILLO_STATES, Out::ArmadilloState),
        ("copper_golem", "weather_state") => named(16, WEATHER_STATES, Out::WeatheringCopperState),
        ("copper_golem", "state") => named(17, COPPER_GOLEM_STATES, Out::CopperGolemState),
        ("pufferfish", "puff_state") => int(17, Form::Int(0, 2)),
        ("sheep", "sheared") => byte(18, Form::Flag(0x10)),
        ("polar_bear", "standing") => boolean(18),
        ("bogged", "sheared") | ("ghast", "charged") => boolean(16),
        ("panda", _) => return panda(key),
        ("wolf" | "cat" | "parrot", "sitting") => byte(18, Form::Flag(0x01)),
        ("wolf" | "cat" | "parrot" | "nautilus" | "zombie_nautilus", "tamed") => {
            byte(18, Form::Flag(0x04))
        }
        ("fox", "sitting") => byte(19, Form::Flag(0x01)),
        ("fox", "crouching") => byte(19, Form::Flag(0x04)),
        ("fox", "interested") => byte(19, Form::Flag(0x08)),
        ("fox", "pouncing") => byte(19, Form::Flag(0x10)),
        ("fox", "sleeping") => byte(19, Form::Flag(0x20)),
        ("fox", "faceplanted") => byte(19, Form::Flag(0x40)),
        ("snow_golem", "pumpkin") => byte(16, Form::Flag(0x10)),
        ("slime" | "magma_cube" | "sulfur_cube", "size") => int(18, Form::Int(1, 127)),
        ("phantom", "size") => int(16, Form::Int(0, 64)),
        ("armor_stand", "small") => byte(15, Form::Flag(0x01)),
        ("armor_stand", "arms") => byte(15, Form::Flag(0x04)),
        ("armor_stand", "no_base_plate") => byte(15, Form::Flag(0x08)),
        _ => return colours(kind, key),
    })
}

fn place(names: &[&str], tag: &Tag) -> Option<u8> {
    let Tag::String(name) = tag else { return None };
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    u8::try_from(names.iter().position(|n| *n == name)?).ok()
}

/// Takes the keys of a villager out of `look` and makes its one value of them:
/// a plains villager of no profession at level 1 unless said otherwise.
///
/// # Errors
///
/// The key of a `VillagerData` that does not fit.
pub fn villager(kind: &str, look: &mut Compound) -> Result<Option<Metadata>, &'static str> {
    let index = match kind {
        "villager" => 19,
        "zombie_villager" => 21,
        _ => return Ok(None),
    };
    let found = ["villager_type", "profession", "level"].map(|key| look.remove(key));
    if found.iter().all(Option::is_none) {
        return Ok(None);
    }
    let [villager_type, profession, level] = found;
    let villager_type = match villager_type {
        Some(tag) => place(VILLAGER_TYPES, &tag).ok_or("villager_type")?,
        None => 2,
    };
    let profession = match profession {
        Some(tag) => place(PROFESSIONS, &tag).ok_or("profession")?,
        None => 0,
    };
    let level = match level {
        Some(Tag::Int(v @ 1..=5)) => u8::try_from(v).map_err(|_| "level")?,
        Some(_) => return Err("level"),
        None => 1,
    };
    let value = MetadataValue::Villager {
        kind: villager_type,
        profession,
        level,
    };
    Ok(Some((index, value)))
}
