//! The sub-predicates after `~`, one for each of vanilla's, named as vanilla names them.

mod book;
mod lists;

use crate::model::command::snbt_tag;
use crate::wire::{Nbt, NbtCompound};

use super::collection::{Range, compound};
use super::view::ItemView;
use super::{PredicateData, Test, sets};

/// A sub-predicate. Those of a component fail where the item does not have it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Sub {
    Damage {
        durability: Range,
        damage: Range,
    },
    CustomData(NbtCompound),
    Lists(lists::Lists),
    Book(book::Book),
    /// The material and the pattern.
    Trim(Option<Vec<String>>, Option<Vec<String>>),
    Jukebox(Option<Vec<String>>),
    Villager(Vec<String>),
}

impl Sub {
    pub(super) fn holds(&self, item: &ItemView, data: &dyn PredicateData) -> bool {
        match self {
            Self::Damage { durability, damage } => {
                let number = |name| item.component(name).and_then(super::collection::whole);
                number("minecraft:damage").is_some_and(|used| {
                    let most = number("minecraft:max_damage").unwrap_or(0);
                    durability.holds(most - used) && damage.holds(used)
                })
            }
            Self::CustomData(want) => {
                let held = item.component("minecraft:custom_data");
                let held = held.and_then(Nbt::as_compound);
                held.map_or_else(|| want.is_empty(), |held| held.holds(want))
            }
            Self::Lists(lists) => lists.holds(item, data),
            Self::Book(book) => book.holds(item),
            Self::Trim(material, pattern) => part(item, "minecraft:trim").is_some_and(|trim| {
                sets::holds(material.as_ref(), trim.get("material"))
                    && sets::holds(pattern.as_ref(), trim.get("pattern"))
            }),
            Self::Jukebox(songs) => item
                .component("minecraft:jukebox_playable")
                .is_some_and(|song| sets::holds(songs.as_ref(), Some(song))),
            Self::Villager(types) => item
                .component("minecraft:villager/variant")
                .is_some_and(|v| sets::holds(Some(types), Some(v))),
        }
    }
}

/// A component that is a compound.
fn part<'a>(item: &'a ItemView, name: &str) -> Option<&'a NbtCompound> {
    item.component(name).and_then(Nbt::as_compound)
}

/// The value of custom data, which a command may also write as SNBT in a string.
pub(super) fn custom_data(value: &Nbt) -> Result<Nbt, String> {
    let read = match value {
        Nbt::String(text) => snbt_tag(text),
        other => Some(other.clone()),
    };
    read.filter(|v| v.as_compound().is_some())
        .ok_or_else(|| "custom data is a compound".to_owned())
}

/// The test of `name~value`, where `name` is a full ID.
pub(super) fn named(name: &str, value: &Nbt, data: &dyn PredicateData) -> Result<Test, String> {
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    let sub = match short {
        "count" => return Range::parse(value).map(Test::Count),
        "damage" => {
            let of = compound(value)?;
            Sub::Damage {
                durability: Range::field(of, "durability")?,
                damage: Range::field(of, "damage")?,
            }
        }
        "custom_data" => Sub::CustomData(compound(&custom_data(value)?)?.clone()),
        "trim" => {
            let of = compound(value)?;
            Sub::Trim(
                sets::field(of, "material", "trim_material", data)?,
                sets::field(of, "pattern", "trim_pattern", data)?,
            )
        }
        "jukebox_playable" => {
            let of = compound(value)?;
            Sub::Jukebox(sets::field(of, "song", "jukebox_song", data)?)
        }
        "villager/variant" => Sub::Villager(sets::set(value, "villager_type", data)?),
        "writable_book_content" | "written_book_content" => {
            Sub::Book(book::Book::parse(short, value, data)?)
        }
        _ => match lists::Lists::parse(short, value, data)? {
            Some(lists) => Sub::Lists(lists),
            // Any other component type: the item has it. The value says nothing.
            None if data.exists("data_component_type", name) => {
                return Ok(Test::Has(name.to_owned()));
            }
            None => return Err(format!("Unknown item predicate '{name}'")),
        },
    };
    Ok(Test::Sub(sub))
}
