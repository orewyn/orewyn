//! Reading providers, and the named ones of `context_int_provider/` and
//! `context_float_provider/`.

use orewyn_model::wire::nbt::path::NbtPath;
use serde_json::Value;

use super::{Holder, Number, Provider};
use crate::vanilla::loot::condition::{Condition, Predicates};
use crate::vanilla::loot::environment;
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json::{self, Fields};

impl Predicates<'_> {
    /// A provider: a number, the name of one or one that is written out.
    pub(crate) fn provider<T: Number>(
        &self,
        value: &Value,
        at: &str,
    ) -> Result<Provider<T>, LootError> {
        if let Some(name) = value.as_str() {
            return self.named_provider(&id(name), at);
        }
        if value.is_number() {
            return Ok(Provider::Constant(T::constant(value, at)?));
        }
        self.opening.budget.nested(at, || {
            let mut fields = Fields::new(value, at)?;
            let kind = fields.id("type")?;
            let provider = self.typed_provider(&kind, &mut fields)?;
            fields.finish()?;
            Ok(provider)
        })
    }

    /// The provider `name`; one that is left out is 0.
    pub(crate) fn named_provider<T: Number>(
        &self,
        name: &Id,
        at: &str,
    ) -> Result<Provider<T>, LootError> {
        let parse = |file: &Value| self.provider(file, name);
        let tags = &self.data.tags;
        let found = self
            .opening
            .file(self.library, T::WHAT, name, at, tags, parse)?;
        Ok(found.unwrap_or_else(|| Provider::Constant(T::default())))
    }

    fn typed_provider<T: Number>(
        &self,
        kind: &str,
        fields: &mut Fields<'_>,
    ) -> Result<Provider<T>, LootError> {
        if let Some(op) = T::unary(kind) {
            return Ok(Provider::Unary(op, self.boxed(fields, "input")?));
        }
        if let Some(op) = T::binary(kind) {
            let (left, right) = match kind {
                "minecraft:pow" => ("base", "exponent"),
                _ => ("left", "right"),
            };
            let left = self.boxed(fields, left)?;
            return Ok(Provider::Binary(op, left, self.boxed(fields, right)?));
        }
        if let Some(op) = T::aggregate(kind) {
            return Ok(Provider::Aggregate(op, self.inputs(fields)?));
        }
        self.other_provider(kind, fields)
    }

    fn other_provider<T: Number>(
        &self,
        kind: &str,
        fields: &mut Fields<'_>,
    ) -> Result<Provider<T>, LootError> {
        let at = fields.at;
        Ok(match kind {
            "minecraft:constant" => Provider::Constant(T::constant(fields.req("value")?, at)?),
            "minecraft:uniform" => {
                let min = self.boxed(fields, "min")?;
                Provider::Uniform(min, self.boxed(fields, "max")?)
            }
            "minecraft:binomial" if T::CONVERT == <i32 as Number>::CONVERT => {
                let n = Box::new(self.provider(fields.req("n")?, at)?);
                let p = Box::new(self.provider(fields.req("p")?, at)?);
                Provider::Binomial(n, p)
            }
            "minecraft:conditional" => {
                let condition = self.condition(fields.req("condition")?, at)?;
                let on_true = self.provider(fields.req("on_true")?, at)?;
                let on_false = self.or_zero(fields, "on_false")?;
                Provider::Cases(vec![(condition, on_true)], on_false)
            }
            "minecraft:number_dispatcher" => {
                let cases = self.cases(fields)?;
                Provider::Cases(cases, self.or_zero(fields, "default")?)
            }
            "minecraft:weighted_list" => Provider::Weighted(self.weighted(fields)?),
            "minecraft:score" if T::score(0).is_some() => {
                let holder = holder(fields.req("target")?, at)?;
                let objective = json::string(fields.req("score")?, at)?.to_owned();
                Provider::Score(holder, objective, self.or_zero(fields, "fallback")?)
            }
            "minecraft:storage" => {
                let storage = fields.id("storage")?.to_string();
                let path = json::string(fields.req("path")?, at)?;
                let path =
                    NbtPath::parse(path).map_err(|why| LootError::invalid(at, why.to_string()))?;
                Provider::Storage(storage, path, self.or_zero(fields, "fallback")?)
            }
            "minecraft:environment_attribute" => {
                let name = fields.id("attribute")?;
                let found = environment::attribute(&name).filter(|_| T::attribute(0.0).is_some());
                let why = || format!("`{name}` cannot be converted to the number");
                Provider::Attribute(found.ok_or_else(|| LootError::invalid(at, why()))?)
            }
            other if other == T::CONVERT => {
                Provider::Convert(Box::new(self.provider(fields.req("input")?, at)?))
            }
            other => return Err(LootError::unsupported(at, "number provider", other)),
        })
    }

    fn boxed<T: Number>(
        &self,
        fields: &mut Fields<'_>,
        key: &str,
    ) -> Result<Box<Provider<T>>, LootError> {
        Ok(Box::new(self.provider(fields.req(key)?, fields.at)?))
    }

    fn or_zero<T: Number>(
        &self,
        fields: &mut Fields<'_>,
        key: &str,
    ) -> Result<Box<Provider<T>>, LootError> {
        let value = fields.take(key);
        let provider = value.map(|v| self.provider(v, fields.at)).transpose()?;
        Ok(Box::new(
            provider.unwrap_or_else(|| Provider::Constant(T::default())),
        ))
    }

    /// A list of providers, or one alone; at least one.
    fn inputs<T: Number>(&self, fields: &mut Fields<'_>) -> Result<Vec<Provider<T>>, LootError> {
        let at = fields.at;
        let value = fields.req("inputs")?;
        let list = value
            .as_array()
            .map_or_else(|| std::slice::from_ref(value), Vec::as_slice);
        if list.is_empty() {
            return Err(LootError::invalid(at, "`inputs` is empty"));
        }
        list.iter().map(|v| self.provider(v, at)).collect()
    }

    fn cases<T: Number>(
        &self,
        fields: &mut Fields<'_>,
    ) -> Result<Vec<(Condition, Provider<T>)>, LootError> {
        let at = fields.at;
        let case = |value: &Value| {
            let mut case = Fields::new(value, at)?;
            let condition = self.condition(case.req("condition")?, at)?;
            let provider = self.provider(case.req("value")?, at)?;
            case.finish()?;
            Ok((condition, provider))
        };
        let cases = json::array(fields.req("cases")?, at)?;
        cases.iter().map(case).collect()
    }

    /// The `distribution` of a `weighted_list`, with a total weight that can be drawn from.
    fn weighted<T: Number>(
        &self,
        fields: &mut Fields<'_>,
    ) -> Result<Vec<(i32, Provider<T>)>, LootError> {
        let at = fields.at;
        let entry = |value: &Value| {
            let mut entry = Fields::new(value, at)?;
            let weight = json::int(entry.req("weight")?, at)?;
            let provider = self.provider(entry.req("data")?, at)?;
            entry.finish()?;
            Ok((weight, provider))
        };
        let list = json::array(fields.req("distribution")?, at)?;
        let list: Vec<(i32, _)> = list.iter().map(entry).collect::<Result<_, LootError>>()?;
        let total = list
            .iter()
            .try_fold(0_i32, |sum, (w, _)| sum.checked_add(*w).filter(|_| *w >= 0));
        match total {
            Some(total) if total > 0 => Ok(list),
            _ => Err(LootError::invalid(at, "the weights cannot be drawn from")),
        }
    }
}

/// The holder of a `score` provider: a target of the context, or a fixed name.
fn holder(value: &Value, at: &str) -> Result<Holder, LootError> {
    if value.is_string() {
        return Ok(Holder::Context);
    }
    let mut fields = Fields::new(value, at)?;
    let holder = match &*fields.id("type")? {
        "minecraft:context" => {
            json::string(fields.req("target")?, at)?;
            Holder::Context
        }
        "minecraft:fixed" => Holder::Fixed(json::string(fields.req("name")?, at)?.to_owned()),
        other => return Err(LootError::unsupported(at, "score provider", other)),
    };
    fields.finish()?;
    Ok(holder)
}
