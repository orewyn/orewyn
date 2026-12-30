//! The facts of each item, from the default components of the item reports. Sets that name
//! a tag are read as they are written, and [`resolve`] resolves them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::model::appearance::DYES;
use crate::model::item::{Equip, Food, ItemKind, ItemTable, Resists, Tool, ToolRule};
use anyhow::Context as _;
use serde_json::Value;

use super::songs::Songs;
use super::{Tags, json, written};

/// The burn time in ticks of each `cooking/time_*` provider of the data, which
/// `extract-data` does not write out.
const FUEL: [(&str, u32); 18] = [
    ("bamboo", 50),
    ("blaze_rod", 2400),
    ("boats", 1200),
    ("coal", 1600),
    ("coal_block", 16000),
    ("dried_kelp_block", 4001),
    ("dry_plants", 100),
    ("hanging_signs", 800),
    ("lava_bucket", 20000),
    ("roots", 300),
    ("wood_blocks", 300),
    ("wood_items_extra_small", 100),
    ("wood_items_large", 200),
    ("wood_items_small", 300),
    ("wood_slabs", 150),
    ("wool", 100),
    ("wool_carpets", 67),
    ("wool_slabs", 50),
];

/// What vanilla leaves behind of an item used up in a recipe, which is in its code.
const REMAINDERS: [(&str, &str); 5] = [
    ("minecraft:water_bucket", "minecraft:bucket"),
    ("minecraft:lava_bucket", "minecraft:bucket"),
    ("minecraft:milk_bucket", "minecraft:bucket"),
    ("minecraft:honey_bottle", "minecraft:glass_bottle"),
    ("minecraft:dragon_breath", "minecraft:glass_bottle"),
];

fn number(value: Option<&Value>) -> Option<u32> {
    u32::try_from(value?.as_u64()?).ok()
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "mining speeds are small numbers"
)]
fn speed(value: Option<&Value>) -> Option<f32> {
    Some(value?.as_f64()? as f32)
}

fn dye(components: &Value) -> Option<u8> {
    let name = components.get("minecraft:dye")?.as_str()?;
    u8::try_from(DYES.iter().position(|d| *d == name)?).ok()
}

fn equip(components: &Value) -> Option<Equip> {
    let slot = components.get("minecraft:equippable")?.get("slot")?;
    Some(match slot.as_str()? {
        "head" => Equip::Head,
        "chest" => Equip::Chest,
        "legs" => Equip::Legs,
        "feet" => Equip::Feet,
        "offhand" => Equip::OffHand,
        _ => return None,
    })
}

fn equip_sound(components: &Value) -> Option<String> {
    let sound = components.get("minecraft:equippable")?.get("equip_sound");
    // The reports leave out the default.
    let sound = sound.map_or(Some("item.armor.equip_generic"), Value::as_str)?;
    Some(sound.strip_prefix("minecraft:").unwrap_or(sound).to_owned())
}

fn swappable(components: &Value) -> bool {
    components.get("minecraft:equippable").is_some_and(|e| {
        // The reports leave out the default.
        e.get("swappable").and_then(Value::as_bool).unwrap_or(true)
    })
}

fn tool(components: &Value) -> anyhow::Result<Option<Tool>> {
    let Some(tool) = components.get("minecraft:tool") else {
        return Ok(None);
    };
    let rules = tool.get("rules").and_then(Value::as_array);
    let rules = rules
        .context("a tool has no rules")?
        .iter()
        .map(|rule| {
            Ok(ToolRule {
                blocks: written(rule.get("blocks").context("a rule has no blocks")?)?,
                speed: speed(rule.get("speed")),
                correct: rule.get("correct_for_drops").and_then(Value::as_bool),
            })
        })
        .collect::<anyhow::Result<_>>()?;
    Ok(Some(Tool {
        rules,
        default_speed: speed(tool.get("default_mining_speed")).unwrap_or(1.0),
        damage_per_block: number(tool.get("damage_per_block")).unwrap_or(1),
    }))
}

/// The items that the `repairable` component names.
fn repairable(components: &Value) -> anyhow::Result<Vec<String>> {
    let named = components
        .get("minecraft:repairable")
        .and_then(|r| r.get("items"));
    Ok(named
        .map_or_else(|| Ok(BTreeSet::new()), written)?
        .into_iter()
        .collect())
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "saturation is a small number"
)]
fn food(components: &Value) -> Option<Food> {
    let food = components.get("minecraft:food")?;
    Some(Food {
        nutrition: number(food.get("nutrition"))?,
        saturation: food.get("saturation")?.as_f64()? as f32,
        // The reports leave out the default.
        always_eat: food.get("can_always_eat").and_then(Value::as_bool) == Some(true),
    })
}

/// The chance of the `compostable` component's tier, as the providers of vanilla
/// (`data/minecraft/context_int_provider/compostable`) give it.
// ponytail: the providers are not extracted; extract them if a data pack should change them.
fn compost(components: &Value) -> u8 {
    let tier = components
        .get("minecraft:compostable")
        .and_then(|c| c.get("layers")?.as_str())
        .and_then(|t| t.strip_prefix("minecraft:compostable/"));
    match tier {
        Some("low") => 30,
        Some("low_medium") => 50,
        Some("medium") => 65,
        Some("medium_high") => 85,
        Some("always_add_one") => 100,
        _ => 0,
    }
}

/// The brews of each `brewing/uses_*` provider of the data, which `extract-data` does not
/// write out.
const BREWING_USES: [(&str, u16); 1] = [("minecraft:brewing/uses_default", 20)];

fn brewing_uses(components: &Value) -> u16 {
    let uses = components
        .get("minecraft:brewing_fuel")
        .and_then(|f| f.get("uses")?.as_str());
    uses.and_then(|u| BREWING_USES.iter().find(|row| row.0 == u))
        .map_or(0, |row| row.1)
}

fn resists(components: &Value) -> Resists {
    let types = components
        .get("minecraft:damage_resistant")
        .and_then(|r| r.get("types")?.as_str());
    Resists::named(types)
}

fn fuel(components: &Value) -> u32 {
    let time = components
        .get("minecraft:cooking_fuel")
        .and_then(|f| f.get("burn_time")?.as_str())
        .and_then(|t| t.strip_prefix("minecraft:cooking/time_"));
    time.and_then(|t| FUEL.iter().find(|f| f.0 == t))
        .map_or(0, |f| f.1)
}

/// The tag of banner patterns that an item provides, by item.
pub(super) type BannerPatterns = BTreeMap<String, String>;

/// Reads the report of each item of `ids`.
pub(super) fn read(
    version: &Path,
    ids: &BTreeMap<String, i32>,
) -> anyhow::Result<(Vec<ItemKind>, BannerPatterns)> {
    let songs = Songs::load(version)?;
    let mut items = Vec::with_capacity(ids.len());
    let mut banner_patterns = BannerPatterns::new();
    for (name, id) in ids {
        let short = name.split_once(':').map_or(name.as_str(), |n| n.1);
        let report = json(&version.join(format!("reports/items/{short}.json")))?;
        let c = report
            .get("components")
            .with_context(|| format!("{name} has no components"))?;
        let provided = c.get("minecraft:provides_banner_patterns");
        if let Some(provided) = provided.and_then(Value::as_str) {
            banner_patterns.insert(name.clone(), provided.to_owned());
        }
        items.push(item(name, *id, c, &songs).with_context(|| name.clone())?);
    }
    Ok((items, banner_patterns))
}

fn item(name: &str, id: i32, c: &Value, songs: &Songs) -> anyhow::Result<ItemKind> {
    let max_stack = number(c.get("minecraft:max_stack_size"))
        .and_then(|n| u8::try_from(n).ok())
        .unwrap_or(1);
    let mut item = ItemKind::plain(name, id, max_stack);
    item.max_damage = number(c.get("minecraft:max_damage")).unwrap_or(0);
    item.equip = equip(c);
    item.swappable = swappable(c);
    item.equip_sound = equip_sound(c);
    item.glider = c.get("minecraft:glider").is_some();
    item.tool = tool(c)?;
    item.repairable = repairable(c)?;
    item.fuel = fuel(c);
    item.brewing_uses = brewing_uses(c);
    item.compost = compost(c);
    item.song = songs.of(c);
    item.instrument = c
        .get("minecraft:instrument")
        .and_then(Value::as_str)
        .map(str::to_owned);
    item.dye = dye(c);
    item.trim_material = c
        .get("minecraft:provides_trim_material")
        .and_then(Value::as_str)
        .map(str::to_owned);
    item.food = food(c);
    item.resists = resists(c);
    item.modifiers = super::modifiers::of(c)?;
    item.remainder = REMAINDERS
        .iter()
        .find(|r| r.0 == name)
        .map(|r| r.1.to_owned());
    Ok(item)
}

/// The table of the items, with the tags that the written sets name.
pub(super) fn resolve(
    mut items: Vec<ItemKind>,
    blocks: &Tags<'_>,
    item_tags: &Tags<'_>,
) -> anyhow::Result<ItemTable> {
    for item in &mut items {
        let name = &item.name;
        for rule in item.tool.iter_mut().flat_map(|tool| &mut tool.rules) {
            let set = blocks.resolve(rule.blocks.iter().map(String::as_str));
            rule.blocks = set.with_context(|| name.clone())?;
        }
        let set = item_tags.resolve(item.repairable.iter().map(String::as_str));
        item.repairable = set.with_context(|| name.clone())?.into_iter().collect();
    }
    Ok(ItemTable::new(items))
}
