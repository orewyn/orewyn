//! Reading `modifier` values: one function or a list of them.

use serde_json::Value;

use super::{Formula, Function, Op};
use crate::vanilla::loot::condition::{Condition, Predicates};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json::{self, Fields};
use crate::vanilla::loot::named::What;
use crate::vanilla::loot::number::{Float, Int};
use crate::vanilla::loot::predicate::ItemPredicate;

impl Predicates<'_> {
    /// The functions of a `modifier` key, in the order they apply.
    pub(crate) fn functions(
        &self,
        value: Option<&Value>,
        at: &str,
    ) -> Result<Vec<Function>, LootError> {
        match value {
            None => Ok(Vec::new()),
            Some(Value::Array(list)) => list.iter().map(|f| self.function(f, at)).collect(),
            Some(one) => Ok(vec![self.function(one, at)?]),
        }
    }

    /// The item modifier `name`; one that is left out changes nothing.
    pub(crate) fn modifier(&self, name: &Id, at: &str) -> Result<Function, LootError> {
        let parse = |file: &Value| self.function(file, name);
        let found = self.opening.file(
            self.library,
            What::Modifier,
            name,
            at,
            &self.data.tags,
            parse,
        )?;
        Ok(found.unwrap_or_else(|| Function {
            condition: None,
            op: Op::Sequence(Vec::new()),
        }))
    }

    pub(crate) fn function(&self, value: &Value, at: &str) -> Result<Function, LootError> {
        if let Some(name) = value.as_str() {
            return self.modifier(&id(name), at);
        }
        self.opening
            .budget
            .nested(at, || self.typed_function(value, at))
    }

    fn typed_function(&self, value: &Value, at: &str) -> Result<Function, LootError> {
        if value.is_array() {
            return Ok(Function {
                condition: None,
                op: Op::Sequence(self.functions(Some(value), at)?),
            });
        }
        let mut fields = Fields::new(value, at)?;
        let kind = fields.id("type")?;
        let condition: Option<Condition> = fields
            .take("condition")
            .map(|c| self.condition(c, at))
            .transpose()?;
        let op = match self.count_op(&kind, &mut fields)? {
            Some(op) => op,
            None => self.stack_op(&kind, &mut fields)?,
        };
        fields.finish()?;
        Ok(Function { condition, op })
    }

    /// The functions that change a count, or choose between other functions.
    fn count_op(&self, kind: &str, fields: &mut Fields<'_>) -> Result<Option<Op>, LootError> {
        let at = fields.at;
        let op = match kind {
            "minecraft:sequence" => {
                Op::Sequence(self.functions(Some(fields.req("functions")?), at)?)
            }
            "minecraft:set_count" => Op::SetCount(
                Int::parse(fields.req("count")?, at)?,
                fields.flag("add", false)?,
            ),
            "minecraft:explosion_decay" => Op::ExplosionDecay,
            "minecraft:apply_bonus" => Op::ApplyBonus(self.enchantment(fields)?, formula(fields)?),
            "minecraft:enchanted_count_increase" => Op::EnchantedCountIncrease {
                enchantment: self.enchantment(fields)?,
                count: Float::parse(fields.req("count")?, at)?,
                limit: fields.int("limit", 0)?,
            },
            "minecraft:limit_count" => {
                let value = fields.req("limit")?;
                if value.is_number() {
                    let exact = Int::parse(value, at)?;
                    Op::LimitCount(Some(exact.clone()), Some(exact))
                } else {
                    let mut range = Fields::new(value, at)?;
                    let mut bound = |key| range.take(key).map(|v| Int::parse(v, at)).transpose();
                    let (min, max) = (bound("min")?, bound("max")?);
                    range.finish()?;
                    Op::LimitCount(min, max)
                }
            }
            "minecraft:discard" => Op::Discard,
            "minecraft:filtered" => {
                let filter = ItemPredicate::parse(fields.req("item_filter")?, self.data, at)?;
                let mut branch = |key| {
                    let found = fields.take(key);
                    found
                        .map(|f| self.function(f, at).map(Box::new))
                        .transpose()
                };
                Op::Filtered {
                    on_pass: branch("on_pass")?,
                    on_fail: branch("on_fail")?,
                    filter: Box::new(filter),
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(op))
    }
}

fn formula(fields: &mut Fields<'_>) -> Result<Formula, LootError> {
    let at = fields.at;
    let kind = fields.id("formula")?;
    let mut parameters =
        |names: [&str; 2], count: usize| -> Result<[Option<&Value>; 2], LootError> {
            let mut out = [None, None];
            if count == 0 {
                return Ok(out);
            }
            let mut object = Fields::new(fields.req("parameters")?, at)?;
            for (slot, name) in out.iter_mut().zip(names).take(count) {
                *slot = Some(object.req(name)?);
            }
            object.finish()?;
            Ok(out)
        };
    let missing = || LootError::invalid(at, "missing formula parameter");
    Ok(match &*kind {
        "minecraft:ore_drops" => Formula::OreDrops,
        "minecraft:uniform_bonus_count" => {
            let [multiplier, _] = parameters(["bonusMultiplier", ""], 1)?;
            Formula::UniformBonus(json::int(multiplier.ok_or_else(missing)?, at)?)
        }
        "minecraft:binomial_with_bonus_count" => {
            let [extra, probability] = parameters(["extra", "probability"], 2)?;
            Formula::Binomial {
                extra: json::int(extra.ok_or_else(missing)?, at)?,
                probability: json::float(probability.ok_or_else(missing)?, at)?,
            }
        }
        other => return Err(LootError::unsupported(at, "function", other)),
    })
}
