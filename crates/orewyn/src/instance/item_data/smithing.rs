//! The recipes of the smithing table.

use std::sync::Arc;

use crate::model::item::{Ingredient, Smithing};
use crate::storage::anvil::crafting::{Transform, Trim};
use anyhow::Context as _;
use serde_json::Value;

use super::recipes::Reader;

impl Reader<'_> {
    fn smithing_inputs(&self, recipe: &Value) -> anyhow::Result<[Ingredient; 3]> {
        let part = |key: &str| {
            let value = recipe.get(key).with_context(|| format!("no {key}"))?;
            self.ingredient(value)
        };
        Ok([part("template")?, part("base")?, part("addition")?])
    }

    pub(super) fn smithing(&self, id: &str, recipe: &Value) -> anyhow::Result<Smithing> {
        let inputs = self.smithing_inputs(recipe)?;
        let transform = Transform {
            inputs: inputs.clone(),
            result: self.stack(recipe)?,
        };
        Ok(Smithing {
            name: id.into(),
            inputs,
            recipe: Arc::new(transform),
        })
    }

    pub(super) fn trim(&self, id: &str, recipe: &Value) -> anyhow::Result<Smithing> {
        let inputs = self.smithing_inputs(recipe)?;
        let pattern = recipe.get("pattern").and_then(Value::as_str);
        let trim = Trim {
            inputs: inputs.clone(),
            pattern: pattern.context("no pattern")?.to_owned(),
        };
        Ok(Smithing {
            name: id.into(),
            inputs,
            recipe: Arc::new(trim),
        })
    }
}
