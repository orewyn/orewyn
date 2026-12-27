//! Reading the functions that change a stack's components.

use std::sync::Arc;

use serde_json::Value;

use super::Op;
use crate::vanilla::loot::condition::Predicates;
use crate::vanilla::loot::data::Registry;
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Components, Id, id};
use crate::vanilla::loot::json::{self, Fields};
use crate::vanilla::loot::number::{Float, Int};

impl Predicates<'_> {
    pub(crate) fn stack_op(&self, kind: &str, fields: &mut Fields<'_>) -> Result<Op, LootError> {
        let at = fields.at;
        Ok(match kind {
            "minecraft:set_damage" => Op::SetDamage(
                Float::parse(fields.req("damage")?, at)?,
                fields.flag("add", false)?,
            ),
            "minecraft:set_potion" => Op::SetPotion(fields.id("id")?),
            "minecraft:set_stew_effect" => Op::SetStewEffect(stew(fields)?),
            "minecraft:set_ominous_bottle_amplifier" => {
                Op::SetOminousBottleAmplifier(Int::parse(fields.req("amplifier")?, at)?)
            }
            "minecraft:set_instrument" => {
                let options = fields.req("options")?;
                Op::SetInstrument(self.data.tags.members(Registry::Instrument, options, at)?)
            }
            "minecraft:set_name" => {
                let name = Arc::new(fields.req("name")?.clone());
                let target = fields.take("target");
                let target = target.map(|t| json::string(t, at).map(id)).transpose()?;
                let target = target.unwrap_or_else(|| id("custom_name"));
                Op::SetComponents(Components::from([(target, name)]))
            }
            "minecraft:set_components" => {
                let map = fields.req("components")?.as_object();
                let map = map.ok_or_else(|| LootError::invalid(at, "components: not an object"))?;
                let entries = map.iter().map(|(k, v)| (id(k), Arc::new(v.clone())));
                Op::SetComponents(entries.collect())
            }
            "minecraft:copy_state" => {
                // Vanilla uses the block only to resolve the property names.
                fields.req("block")?;
                let properties = json::array(fields.req("properties")?, at)?;
                let properties = properties
                    .iter()
                    .map(|p| json::string(p, at).map(str::to_owned));
                Op::CopyState(properties.collect::<Result<_, _>>()?)
            }
            "minecraft:copy_components" => {
                let source = json::string(fields.req("source")?, at)?;
                if source != "block_entity" {
                    return Err(LootError::unsupported(at, "key", source));
                }
                let include = fields.take("include").map(|v| ids(v, at)).transpose()?;
                let exclude = fields.take("exclude").map(|v| ids(v, at)).transpose()?;
                Op::CopyComponents(include, exclude.unwrap_or_default())
            }
            "minecraft:furnace_smelt" => Op::FurnaceSmelt(fields.flag("use_input_count", true)?),
            "minecraft:exploration_map" => {
                let text = |v: Option<&Value>, default: &str| {
                    v.map_or(Ok(default), |v| json::string(v, at))
                        .map(str::to_owned)
                };
                Op::ExplorationMap {
                    destination: text(fields.take("destination"), "#minecraft:on_treasure_maps")?,
                    decoration: text(fields.take("decoration"), "minecraft:woodland_mansion")?,
                    zoom: fields.int("zoom", 2)?,
                    skip_existing: fields.flag("skip_existing_chunks", true)?,
                }
            }
            "minecraft:set_enchantments" => self.set_enchantments(fields)?,
            "minecraft:enchant_randomly" => {
                let options = self.options(fields)?;
                let compatible = fields.flag("only_compatible", true)?;
                no_trade_cost(fields)?;
                Op::EnchantRandomly(options, compatible)
            }
            "minecraft:enchant_with_levels" => {
                let levels = Int::parse(fields.req("levels")?, at)?;
                let options = self.options(fields)?;
                no_trade_cost(fields)?;
                Op::EnchantWithLevels(levels, options)
            }
            other => return Err(LootError::unsupported(at, "function", other)),
        })
    }

    fn set_enchantments(&self, fields: &mut Fields<'_>) -> Result<Op, LootError> {
        let at = fields.at;
        let map = fields.take("enchantments").and_then(Value::as_object);
        let mut levels = Vec::new();
        for (name, value) in map.into_iter().flatten() {
            let name = id(name);
            if self.data.enchantments.index(&name).is_none() {
                return Err(LootError::invalid(
                    at,
                    format!("unknown enchantment `{name}`"),
                ));
            }
            levels.push((name, Int::parse(value, at)?));
        }
        Ok(Op::SetEnchantments(levels, fields.flag("add", false)?))
    }

    /// The positions of the `options`, or of every enchantment without it.
    fn options(&self, fields: &mut Fields<'_>) -> Result<Vec<usize>, LootError> {
        let at = fields.at;
        let enchantments = &self.data.enchantments;
        let Some(options) = fields.take("options") else {
            return Ok((0..enchantments.len()).collect());
        };
        let names = self.data.tags.members(Registry::Enchantment, options, at)?;
        let find = |name: &Id| {
            let unknown = || LootError::invalid(at, format!("unknown enchantment `{name}`"));
            enchantments.index(name).ok_or_else(unknown)
        };
        names.iter().map(find).collect()
    }
}

/// The trade cost component belongs to villager trades, which are not loot here.
fn no_trade_cost(fields: &mut Fields<'_>) -> Result<(), LootError> {
    if fields.flag("include_additional_cost_component", false)? {
        let name = "include_additional_cost_component";
        return Err(LootError::unsupported(fields.at, "key", name));
    }
    Ok(())
}

fn stew(fields: &mut Fields<'_>) -> Result<Vec<(Id, Int)>, LootError> {
    let at = fields.at;
    let effects = json::array(fields.req("effects")?, at)?;
    effects
        .iter()
        .map(|effect| {
            let mut effect = Fields::new(effect, at)?;
            let kind = effect.id("type")?;
            let duration = Int::parse(effect.req("duration")?, at)?;
            effect.finish()?;
            Ok((kind, duration))
        })
        .collect()
}

fn ids(value: &Value, at: &str) -> Result<Vec<Id>, LootError> {
    let list = json::array(value, at)?;
    list.iter().map(|v| json::string(v, at).map(id)).collect()
}
