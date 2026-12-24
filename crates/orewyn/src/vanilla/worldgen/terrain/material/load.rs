//! Reading material rules and conditions from the JSON of `worldgen/material_rule` and
//! `worldgen/material_condition`.

use serde_json::Value;

use super::bandlands::BandlandsRule;
use super::conditions::{
    AbovePreliminarySurface, Biome, Hole, NoiseThreshold, Not, Steep, StoneDepth, Temperature,
    VerticalGradient, Water, YAbove,
};
use super::{BlockRule, ConditionRule, MaterialCondition, MaterialRule, SequenceRule};
use crate::vanilla::worldgen::carver::VerticalAnchor;
use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::random::{PositionalFactory, RandomSource};
use crate::vanilla::worldgen::state::RandomState;
use crate::vanilla::worldgen::terrain::Block;

/// Reads a rule type that this module does not know (vanilla's `ore_vein`): `Ok(None)` for
/// a type the hook does not know either.
pub type RuleHook<'a> =
    &'a dyn Fn(&str, &Value) -> Result<Option<Box<dyn MaterialRule>>, DataError>;

/// What a loader needs: the data, the seed's state, and a hook for extra rule types.
pub struct Loader<'a> {
    data: &'a WorldgenData,
    state: &'a RandomState,
    hook: RuleHook<'a>,
}

fn bad(what: impl Into<String>) -> DataError {
    DataError::invalid(format!("material rule: {}", what.into()))
}

fn type_of(json: &Value) -> Result<&str, DataError> {
    let ty = json
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| bad("missing type"))?;
    Ok(ty.strip_prefix("minecraft:").unwrap_or(ty))
}

fn int(json: &Value, key: &str) -> Result<i32, DataError> {
    json.get(key)
        .and_then(Value::as_i64)
        .and_then(|i| i32::try_from(i).ok())
        .ok_or_else(|| bad(format!("missing integer {key}")))
}

fn boolean(json: &Value, key: &str) -> Result<bool, DataError> {
    json.get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| bad(format!("missing boolean {key}")))
}

fn text<'v>(json: &'v Value, key: &str) -> Result<&'v str, DataError> {
    json.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| bad(format!("missing string {key}")))
}

impl<'a> Loader<'a> {
    /// A loader over `data` for the world of `state`; `hook` reads extra rule types.
    #[must_use]
    pub fn new(data: &'a WorldgenData, state: &'a RandomState, hook: RuleHook<'a>) -> Self {
        Self { data, state, hook }
    }

    /// The rule `id` of `worldgen/material_rule`, such as `minecraft:overworld`.
    ///
    /// # Errors
    /// When a file is missing or malformed.
    pub fn load_rule(&self, id: &str) -> Result<Box<dyn MaterialRule>, DataError> {
        self.rule(&*self.data.read("material_rule", id)?)
    }

    /// A rule: an object, or the id of a rule file.
    ///
    /// # Errors
    /// When the JSON is malformed or names an unknown type.
    pub fn rule(&self, json: &Value) -> Result<Box<dyn MaterialRule>, DataError> {
        if let Some(id) = json.as_str() {
            return self.load_rule(id);
        }
        match type_of(json)? {
            "block" => Ok(Box::new(BlockRule(block(&json["result_state"])?))),
            "bandlands" => Ok(Box::new(BandlandsRule)),
            "sequence" => {
                let items = json
                    .get("sequence")
                    .and_then(Value::as_array)
                    .ok_or_else(|| bad("sequence without a list"))?;
                let rules: Result<Vec<_>, _> = items.iter().map(|r| self.rule(r)).collect();
                Ok(Box::new(SequenceRule(rules?)))
            }
            "condition" => Ok(Box::new(ConditionRule {
                condition: self.condition(&json["if_true"])?,
                then_run: self.rule(&json["then_run"])?,
            })),
            other => (self.hook)(other, json)?.ok_or_else(|| bad(format!("unknown type {other}"))),
        }
    }

    /// A condition: an object, or the id of a condition file.
    ///
    /// # Errors
    /// When the JSON is malformed or names an unknown type.
    pub fn condition(&self, json: &Value) -> Result<Box<dyn MaterialCondition>, DataError> {
        if let Some(id) = json.as_str() {
            return self.condition(&*self.data.read("material_condition", id)?);
        }
        let anchors = self.state.anchors();
        let anchor = |key: &str| -> Result<i32, DataError> {
            Ok(
                VerticalAnchor::parse(json.get(key).ok_or_else(|| bad(format!("missing {key}")))?)?
                    .resolve(anchors),
            )
        };
        Ok(match type_of(json)? {
            "biome" => Box::new(Biome(biome_ids(&json["biome_is"])?)),
            "not" => Box::new(Not(self.condition(&json["invert"])?)),
            "steep" => Box::new(Steep),
            "hole" => Box::new(Hole),
            "temperature" => Box::new(Temperature),
            "above_preliminary_surface" => Box::new(AbovePreliminarySurface),
            "y_above" => Box::new(YAbove {
                anchor_y: anchor("anchor")?,
                surface_depth_multiplier: int(json, "surface_depth_multiplier")?,
                add_stone_depth: boolean(json, "add_stone_depth")?,
            }),
            "water" => Box::new(Water {
                offset: int(json, "offset")?,
                surface_depth_multiplier: int(json, "surface_depth_multiplier")?,
                add_stone_depth: boolean(json, "add_stone_depth")?,
            }),
            "stone_depth" => Box::new(StoneDepth {
                offset: int(json, "offset")?,
                add_surface_depth: boolean(json, "add_surface_depth")?,
                secondary_depth_range: int(json, "secondary_depth_range")?,
                ceiling: text(json, "surface_type")? == "ceiling",
            }),
            "noise_threshold" => Box::new(NoiseThreshold {
                noise: self.state.noise(text(json, "noise")?)?,
                min_threshold: float(json, "min_threshold")?,
                max_threshold: float(json, "max_threshold")?,
                is_3d: json.get("is_3d").and_then(Value::as_bool).unwrap_or(false),
            }),
            "vertical_gradient" => {
                let name = text(json, "random_name")?;
                let name = if name.contains(':') {
                    name.to_owned()
                } else {
                    format!("minecraft:{name}")
                };
                // `getOrCreateRandomFactory(name)`: `random.fromHashOf(name).forkPositional()`.
                let factory = self.state.random().with_hash_of(&name).fork_positional();
                Box::new(VerticalGradient {
                    true_at_and_below: anchor("true_at_and_below")?,
                    false_at_and_above: anchor("false_at_and_above")?,
                    factory,
                })
            }
            other => return Err(bad(format!("unknown condition type {other}"))),
        })
    }
}

fn float(json: &Value, key: &str) -> Result<f64, DataError> {
    json.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| bad(format!("missing number {key}")))
}

fn biome_ids(json: &Value) -> Result<Vec<String>, DataError> {
    let one = |v: &Value| {
        v.as_str()
            .filter(|s| !s.starts_with('#'))
            .map(str::to_owned)
            .ok_or_else(|| bad("biome_is entry"))
    };
    match json.as_array() {
        Some(list) => list.iter().map(one).collect(),
        None => Ok(vec![one(json)?]),
    }
}

/// A block state: a name, or a `Name` with `Properties`.
pub(crate) fn block(json: &Value) -> Result<Block, DataError> {
    if let Some(name) = json.as_str() {
        return Ok(Block::new(name));
    }
    let name = text(json, "Name")?;
    let Some(props) = json.get("Properties").and_then(Value::as_object) else {
        return Ok(Block::new(name));
    };
    let list: Vec<String> = props
        .iter()
        .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default()))
        .collect();
    Ok(Block::new(&format!("{name}[{}]", list.join(","))))
}
