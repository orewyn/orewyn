//! Reading conditions, and the named ones of `data/minecraft/predicate/`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use serde_json::Value;

use super::{Condition, Target};
use crate::vanilla::loot::data::LootData;
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json::{self, Fields};
use crate::vanilla::loot::number::{Float, LevelValue};
use crate::vanilla::loot::predicate::{
    BlockPredicate, Damage, EntityPredicate, ItemPredicate, LocationPredicate,
};

/// The named predicates, parsed on first use and copied into each table.
pub(crate) struct Predicates<'a> {
    files: BTreeMap<Id, Value>,
    pub(crate) data: &'a LootData,
    open: RefCell<Vec<Id>>,
}

impl<'a> Predicates<'a> {
    pub(crate) fn new(files: BTreeMap<Id, Value>, data: &'a LootData) -> Self {
        Self {
            files,
            data,
            open: RefCell::default(),
        }
    }

    pub(crate) fn condition(&self, value: &Value, at: &str) -> Result<Condition, LootError> {
        if let Some(name) = value.as_str() {
            return self.named(&id(name), at);
        }
        let mut fields = Fields::new(value, at)?;
        let kind = fields.id("type")?;
        let condition = self.typed(&kind, &mut fields)?;
        fields.finish()?;
        Ok(condition)
    }

    fn named(&self, name: &Id, at: &str) -> Result<Condition, LootError> {
        let file = self
            .files
            .get(name)
            .ok_or_else(|| LootError::invalid(at, format!("unknown predicate `{name}`")))?;
        if self.open.borrow().contains(name) {
            return Err(LootError::invalid(at, format!("`{name}` contains itself")));
        }
        self.open.borrow_mut().push(Id::clone(name));
        let condition = self.condition(file, name);
        self.open.borrow_mut().pop();
        condition
    }

    fn typed(&self, kind: &str, fields: &mut Fields<'_>) -> Result<Condition, LootError> {
        let (data, at) = (self.data, fields.at);
        Ok(match kind {
            "minecraft:survives_explosion" => Condition::SurvivesExplosion,
            "minecraft:killed_by_player" => Condition::KilledByPlayer,
            "minecraft:match_block" => Condition::MatchBlock(BlockPredicate::take(fields, data)?),
            "minecraft:inverted" => {
                Condition::Inverted(Box::new(self.condition(fields.req("term")?, at)?))
            }
            "minecraft:any_of" => Condition::AnyOf(self.terms(fields)?),
            "minecraft:all_of" => Condition::AllOf(self.terms(fields)?),
            "minecraft:random_chance" => {
                Condition::RandomChance(Float::parse(fields.req("chance")?, at)?)
            }
            "minecraft:random_chance_with_enchanted_bonus" => Condition::RandomChanceEnchanted {
                unenchanted: json::float(fields.req("unenchanted_chance")?, at)?,
                enchanted: LevelValue::parse(fields.req("enchanted_chance")?, at)?,
                enchantment: self.enchantment(fields)?,
            },
            "minecraft:table_bonus" => {
                let enchantment = self.enchantment(fields)?;
                let chances = json::array(fields.req("chances")?, at)?;
                let chances = chances.iter().map(|c| json::float(c, at));
                Condition::TableBonus(enchantment, chances.collect::<Result<_, _>>()?)
            }
            "minecraft:match_tool" => {
                let predicate = fields.take("predicate");
                let predicate = predicate.map(|p| ItemPredicate::parse(p, data, at));
                Condition::MatchTool(predicate.transpose()?)
            }
            "minecraft:damage_source_properties" => {
                let predicate = fields.take("predicate");
                let predicate = predicate.map(|p| Damage::parse(p, data, at).map(Box::new));
                Condition::DamageSource(predicate.transpose()?)
            }
            "minecraft:entity_properties" => {
                let target = match json::string(fields.req("entity")?, at)? {
                    "this" => Target::This,
                    "attacker" => Target::Attacker,
                    "direct_attacker" => Target::DirectAttacker,
                    other => return Err(LootError::unsupported(at, "key", other)),
                };
                let predicate = fields.take("predicate");
                let predicate =
                    predicate.map(|p| EntityPredicate::parse(p, data, at).map(Box::new));
                Condition::EntityProperties(target, predicate.transpose()?)
            }
            "minecraft:location_check" => {
                let offset = [
                    fields.int("offsetX", 0)?,
                    fields.int("offsetY", 0)?,
                    fields.int("offsetZ", 0)?,
                ];
                let predicate = fields.take("predicate");
                let predicate =
                    predicate.map(|p| LocationPredicate::parse(p, data, at).map(Box::new));
                Condition::LocationCheck(predicate.transpose()?, offset)
            }
            other => return Err(LootError::unsupported(at, "condition", other)),
        })
    }

    fn terms(&self, fields: &mut Fields<'_>) -> Result<Vec<Condition>, LootError> {
        let terms = json::array(fields.req("terms")?, fields.at)?;
        terms.iter().map(|t| self.condition(t, fields.at)).collect()
    }

    /// The `enchantment` key, which must name an enchantment.
    pub(crate) fn enchantment(&self, fields: &mut Fields<'_>) -> Result<Id, LootError> {
        let name = fields.id("enchantment")?;
        match self.data.enchantments.index(&name) {
            Some(_) => Ok(name),
            None => Err(LootError::invalid(
                fields.at,
                format!("unknown enchantment `{name}`"),
            )),
        }
    }
}
