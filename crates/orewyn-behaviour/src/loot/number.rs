//! Number providers: `ContextIntProvider` and `ContextFloatProvider`.

use serde_json::Value;

use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::json::{self, Fields};
use crate::vanilla::loot::random::{LootRandom, between};
use crate::vanilla::loot::roll::MAX_STACK_COUNT;

/// A whole number that may be drawn.
#[derive(Clone, Debug)]
pub(crate) enum Int {
    Constant(i32),
    Uniform(Box<Int>, Box<Int>),
    Binomial(Box<Int>, Box<Float>),
}

/// A float that may be drawn.
#[derive(Clone, Debug)]
pub(crate) enum Float {
    Constant(f32),
    Uniform(Box<Float>, Box<Float>),
}

impl Int {
    pub(crate) fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        if value.is_number() {
            return Ok(Self::Constant(json::int(value, at)?));
        }
        let mut fields = Fields::new(value, at)?;
        let kind = fields.id("type")?;
        let parsed = match &*kind {
            "minecraft:constant" => Self::Constant(json::int(fields.req("value")?, at)?),
            "minecraft:uniform" => Self::Uniform(
                Box::new(Self::parse(fields.req("min")?, at)?),
                Box::new(Self::parse(fields.req("max")?, at)?),
            ),
            "minecraft:binomial" => Self::Binomial(
                Box::new(Self::parse(fields.req("n")?, at)?),
                Box::new(Float::parse(fields.req("p")?, at)?),
            ),
            other => return Err(LootError::unsupported(at, "number provider", other)),
        };
        fields.finish()?;
        Ok(parsed)
    }

    pub(crate) fn get(&self, random: &mut dyn LootRandom) -> i32 {
        match self {
            Self::Constant(value) => *value,
            Self::Uniform(min, max) => {
                let min = min.get(random);
                let max = max.get(random);
                between(random, min, max)
            }
            Self::Binomial(n, p) => {
                let n = n.get(random);
                let p = p.get(random);
                (0..n.min(MAX_STACK_COUNT)).fold(0, |hits, _| hits + i32::from(random.float() < p))
            }
        }
    }
}

impl Float {
    pub(crate) fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        if value.is_number() {
            return Ok(Self::Constant(json::float(value, at)?));
        }
        let mut fields = Fields::new(value, at)?;
        let kind = fields.id("type")?;
        let parsed = match &*kind {
            "minecraft:constant" => Self::Constant(json::float(fields.req("value")?, at)?),
            "minecraft:uniform" => Self::Uniform(
                Box::new(Self::parse(fields.req("min")?, at)?),
                Box::new(Self::parse(fields.req("max")?, at)?),
            ),
            other => return Err(LootError::unsupported(at, "number provider", other)),
        };
        fields.finish()?;
        Ok(parsed)
    }

    pub(crate) fn get(&self, random: &mut dyn LootRandom) -> f32 {
        match self {
            Self::Constant(value) => *value,
            Self::Uniform(min, max) => {
                let min = min.get(random);
                let max = max.get(random);
                if min >= max {
                    min
                } else {
                    random.float() * (max - min) + min
                }
            }
        }
    }
}

/// `LevelBasedValue`: a number that depends on an enchantment level.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LevelValue {
    base: f32,
    per_level_above_first: f32,
}

impl LevelValue {
    pub(crate) fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        if value.is_number() {
            return Ok(Self {
                base: json::float(value, at)?,
                per_level_above_first: 0.0,
            });
        }
        let mut fields = Fields::new(value, at)?;
        let kind = fields.id("type")?;
        if &*kind != "minecraft:linear" {
            return Err(LootError::unsupported(at, "number provider", &kind));
        }
        let parsed = Self {
            base: json::float(fields.req("base")?, at)?,
            per_level_above_first: json::float(fields.req("per_level_above_first")?, at)?,
        };
        fields.finish()?;
        Ok(parsed)
    }

    pub(crate) fn get(self, level: i32) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "levels are at most 255")]
        let above = (level - 1) as f32;
        self.base + self.per_level_above_first * above
    }
}
