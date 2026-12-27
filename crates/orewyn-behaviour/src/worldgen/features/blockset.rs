//! Block states and sets of blocks from feature JSON.

use serde_json::Value;

use super::provider::bad;
use super::region::Shared;
use super::registry::{State, StateRegistry};
use crate::vanilla::worldgen::data::DataError;

/// Reads a block state: a block name, or `{"Name": ..., "Properties": {...}}`.
///
/// # Errors
/// For an unknown block.
pub fn parse_state(registry: &StateRegistry, v: &Value) -> Result<State, DataError> {
    let (name, props) = match v {
        Value::String(s) => (s.as_str(), None),
        Value::Object(o) => (
            o.get("Name")
                .or_else(|| o.get("id"))
                .and_then(Value::as_str)
                .ok_or_else(|| bad("state Name"))?,
            o.get("Properties")
                .or_else(|| o.get("properties"))
                .and_then(Value::as_object),
        ),
        _ => return Err(bad("block state")),
    };
    let mut state = registry
        .default_state(name)
        .ok_or_else(|| bad(format!("unknown block {name}")))?;
    for (k, value) in props.into_iter().flatten() {
        state = registry.with(state, k, value.as_str().unwrap_or_default());
    }
    Ok(state)
}

/// A `HolderSet<Block>`: names and tags.
#[derive(Clone, Debug, Default)]
pub struct BlockSet {
    names: Vec<String>,
    tags: Vec<String>,
}

impl BlockSet {
    /// Reads `"minecraft:x"`, `"#minecraft:tag"` or a list of names.
    ///
    /// # Errors
    /// For other shapes.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let mut set = Self::default();
        match v {
            Value::String(s) => set.add(s),
            Value::Array(a) => {
                for item in a {
                    set.add(item.as_str().ok_or_else(|| bad("block set"))?);
                }
            }
            _ => return Err(bad("block set")),
        }
        Ok(set)
    }

    fn add(&mut self, s: &str) {
        match s.strip_prefix('#') {
            Some(tag) => self.tags.push(tag.to_owned()),
            None => self.names.push(s.to_owned()),
        }
    }

    /// `state.is(set)`.
    #[must_use]
    pub fn contains(&self, shared: &Shared, state: State) -> bool {
        let name = shared.registry.name(state);
        self.names.iter().any(|n| n == name)
            || self.tags.iter().any(|t| shared.blocks.contains(t, name))
    }
}
