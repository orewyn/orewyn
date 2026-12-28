//! The calls of `host:registry` and how their answers are read.

use alloc::string::String;
use alloc::vec::Vec;
use core::str::FromStr;

use super::{BiomeClimate, BlockProperties, Food, ItemProperties};
use crate::blocks::{BiomeId, BlockState};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::registry::read;

/// The value of `key` in `key=value` lines.
fn value<T: FromStr>(lines: &str, key: &str) -> Option<T> {
    lines
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?
        .parse()
        .ok()
}

fn block_of(lines: &str) -> Option<BlockProperties> {
    Some(BlockProperties {
        solid: value(lines, "solid")?,
        full_cube: value(lines, "full-cube")?,
        replaceable: value(lines, "replaceable")?,
        air: value(lines, "air")?,
        liquid: value(lines, "liquid")?,
        requires_tool: value(lines, "requires-tool")?,
        hardness: value(lines, "hardness")?,
        light_emission: value(lines, "light-emission")?,
        light_opacity: value(lines, "light-opacity")?,
        map_color: value(lines, "map-color")?,
        fluid_map_color: value(lines, "fluid-map-color")?,
    })
}

fn item_of(lines: &str) -> Option<ItemProperties> {
    let food = value(lines, "food-nutrition").and_then(|nutrition| {
        Some(Food {
            nutrition,
            saturation: value(lines, "food-saturation")?,
            always_eat: value(lines, "food-always-eat")?,
        })
    });
    Some(ItemProperties {
        max_stack: value(lines, "max-stack")?,
        max_damage: value(lines, "max-damage")?,
        food,
    })
}

fn climate_of(lines: &str) -> Option<BiomeClimate> {
    Some(BiomeClimate {
        temperature: value(lines, "temperature")?,
        frozen: value(lines, "frozen")?,
        precipitation: value(lines, "precipitation")?,
        increased_fire_burnout: value(lines, "increased-fire-burnout")?,
    })
}

fn unreadable() -> Error {
    Error::from(String::from(
        "the host answered with properties this SDK cannot read",
    ))
}

impl Ctx {
    /// The properties of a block state.
    ///
    /// # Errors
    ///
    /// When no such state exists or the permission is missing.
    pub fn block_properties(&mut self, state: BlockState) -> Result<BlockProperties, Error> {
        block_of(&read::block(state.0)?).ok_or_else(unreadable)
    }

    /// The properties of an item, such as `minecraft:bread`.
    ///
    /// # Errors
    ///
    /// When no such item exists or the permission is missing.
    pub fn item_properties(&mut self, name: &str) -> Result<ItemProperties, Error> {
        item_of(&read::item(name)?).ok_or_else(unreadable)
    }

    /// The blocks in a block tag, such as `minecraft:logs`.
    ///
    /// # Errors
    ///
    /// When there is no such tag or the permission is missing.
    pub fn block_tag(&mut self, tag: &str) -> Result<Vec<String>, Error> {
        Ok(read::tag("block", tag)?.lines().map(String::from).collect())
    }

    /// The items in an item tag, such as `minecraft:beds`.
    ///
    /// # Errors
    ///
    /// When there is no such tag or the permission is missing.
    pub fn item_tag(&mut self, tag: &str) -> Result<Vec<String>, Error> {
        Ok(read::tag("item", tag)?.lines().map(String::from).collect())
    }

    /// Whether a block, named with or without properties, is in a block tag.
    ///
    /// # Errors
    ///
    /// When there is no such block or tag or the permission is missing.
    pub fn block_tagged(&mut self, block: &str, tag: &str) -> Result<bool, Error> {
        Ok(read::tagged("block", tag, block)?)
    }

    /// Whether an item is in an item tag.
    ///
    /// # Errors
    ///
    /// When there is no such item or tag or the permission is missing.
    pub fn item_tagged(&mut self, item: &str, tag: &str) -> Result<bool, Error> {
        Ok(read::tagged("item", tag, item)?)
    }

    /// Whether mining `state` with `item` drops the block, as far as the tool decides it. An
    /// empty name is an empty hand.
    ///
    /// # Errors
    ///
    /// When there is no such item or state or the permission is missing.
    pub fn correct_tool(&mut self, item: &str, state: BlockState) -> Result<bool, Error> {
        Ok(read::correct_tool(item, state.0)?)
    }

    /// The state with one property changed: `with_property(stairs, "facing", "north")`.
    ///
    /// # Errors
    ///
    /// When the block has no such property, the property no such value, or the permission is
    /// missing.
    pub fn with_property(
        &mut self,
        state: BlockState,
        property: &str,
        value: &str,
    ) -> Result<BlockState, Error> {
        Ok(BlockState(read::with_property(state.0, property, value)?))
    }

    /// The biome of a name such as `minecraft:plains` or `plains`, as [`Ctx::biomes`] answers it.
    ///
    /// # Errors
    ///
    /// When there is no such biome or the permission is missing.
    pub fn biome_id(&mut self, name: &str) -> Result<BiomeId, Error> {
        Ok(BiomeId(read::biome_id(name)?))
    }

    /// The name of a biome, with its namespace.
    ///
    /// # Errors
    ///
    /// When there is no such biome or the permission is missing.
    pub fn biome_name(&mut self, biome: BiomeId) -> Result<String, Error> {
        Ok(read::biome_name(biome.0)?)
    }

    /// The climate of a biome.
    ///
    /// # Errors
    ///
    /// When there is no such biome or the permission is missing.
    pub fn biome_climate(&mut self, biome: BiomeId) -> Result<BiomeClimate, Error> {
        climate_of(&read::biome_climate(biome.0)?).ok_or_else(unreadable)
    }
}
