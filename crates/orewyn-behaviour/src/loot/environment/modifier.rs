//! What a dimension type, a biome or a timeline does to the value of a float attribute.

use serde_json::Value;

use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::json::{self, Fields};

/// The `modifier` of an entry or a track.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum Modifier {
    #[default]
    Override,
    AlphaBlend,
    Add,
    Subtract,
    Multiply,
    Minimum,
    Maximum,
}

/// The argument of a modifier; `alpha` is that of `alpha_blend` alone.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Argument {
    pub(crate) value: f32,
    pub(crate) alpha: f32,
}

impl Argument {
    /// A number, or the `value` and `alpha` that `alpha_blend` also takes.
    pub(crate) fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        if value.is_number() {
            let value = json::float(value, at)?;
            return Ok(Self { value, alpha: 1.0 });
        }
        let mut fields = Fields::new(value, at)?;
        let value = json::float(fields.req("value")?, at)?;
        let alpha = fields.take("alpha").map(|a| json::float(a, at));
        let alpha = alpha.transpose()?.unwrap_or(1.0);
        fields.finish()?;
        Ok(Self { value, alpha })
    }

    /// The argument `part` of the way to `to`.
    pub(crate) fn lerp(self, part: f32, to: Self) -> Self {
        Self {
            value: lerp(part, self.value, to.value),
            alpha: lerp(part, self.alpha, to.alpha),
        }
    }
}

/// `Mth.lerp`.
pub(crate) fn lerp(part: f32, from: f32, to: f32) -> f32 {
    from + part * (to - from)
}

impl Modifier {
    pub(crate) fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        Ok(match json::string(value, at)? {
            "override" => Self::Override,
            "alpha_blend" => Self::AlphaBlend,
            "add" => Self::Add,
            "subtract" => Self::Subtract,
            "multiply" => Self::Multiply,
            "minimum" => Self::Minimum,
            "maximum" => Self::Maximum,
            other => return Err(LootError::unsupported(at, "attribute modifier", other)),
        })
    }

    pub(crate) fn apply(self, subject: f32, argument: Argument) -> f32 {
        let value = argument.value;
        match self {
            Self::Override => value,
            Self::AlphaBlend => lerp(argument.alpha, subject, value),
            Self::Add => subject + value,
            Self::Subtract => subject - value,
            Self::Multiply => subject * value,
            Self::Minimum => subject.min(value),
            Self::Maximum => subject.max(value),
        }
    }
}

/// An attribute of a dimension type or a biome: a value, or a modifier and its argument.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry(Modifier, Argument);

impl Entry {
    pub(crate) fn parse(value: &Value, at: &str) -> Result<Self, LootError> {
        if value.is_number() {
            return Ok(Self(Modifier::Override, Argument::parse(value, at)?));
        }
        let mut fields = Fields::new(value, at)?;
        let modifier = Modifier::parse(fields.req("modifier")?, at)?;
        let argument = Argument::parse(fields.req("argument")?, at)?;
        fields.finish()?;
        Ok(Self(modifier, argument))
    }

    pub(crate) fn apply(self, subject: f32) -> f32 {
        self.0.apply(subject, self.1)
    }
}
