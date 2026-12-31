//! The block state registry: every state's block, properties and behaviour flags, read from the
//! extracted `reports/blocks.json` and `reports/block_flags.json`.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeMap;

use orewyn_shared::world::tag::from_json;
use orewyn_shared::world::{Compound, Tag};
use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;

/// A block state, as its registry ID.
pub type State = u32;

pub mod flag;
mod load;
mod read;
mod stored;

use self::read::BlockEntry;

#[derive(PartialEq)]
struct BlockInfo {
    name: String,
    /// Property names and their values, in the report's order.
    properties: Vec<(String, Vec<String>)>,
    /// State IDs by the mixed radix index of the property value indices.
    ids: Vec<State>,
    default: State,
}

/// All block states.
pub struct StateRegistry {
    blocks: Vec<BlockInfo>,
    by_name: BTreeMap<String, usize>,
    /// Block index and the value index of each property, for each state.
    states: Vec<(u32, Vec<u8>)>,
    flags: Vec<u64>,
    /// The class chain of each block, from its own class up.
    classes: Vec<Vec<String>>,
    /// The data of a new block entity of each block that has one.
    block_entities: Vec<Option<Compound>>,
    by_text: std::sync::Mutex<BTreeMap<String, State>>,
}

#[expect(
    clippy::len_without_is_empty,
    reason = "nobody asks a registry whether it has no states"
)]
impl StateRegistry {
    /// The number of states.
    #[must_use]
    pub fn len(&self) -> usize {
        self.states.len()
    }

    fn block(&self, state: State) -> &BlockInfo {
        &self.blocks[self.states[state as usize].0 as usize]
    }

    /// The block name of a state, such as `minecraft:oak_leaves`.
    #[must_use]
    pub fn name(&self, state: State) -> &str {
        &self.block(state).name
    }

    /// The index of the block of a state, the same for all of its states.
    #[must_use]
    pub fn block_index(&self, state: State) -> u32 {
        self.states[state as usize].0
    }

    /// The default state of a block, or `None` for an unknown name.
    #[must_use]
    pub fn default_state(&self, name: &str) -> Option<State> {
        self.by_name.get(name).map(|&i| self.blocks[i].default)
    }

    /// Whether the block of a state is of the Java class (or a subclass of it).
    #[must_use]
    pub fn is_class(&self, state: State, class: &str) -> bool {
        self.classes[self.states[state as usize].0 as usize]
            .iter()
            .any(|c| c == class)
    }

    /// The data of a new block entity at a state, or `None` when the block has none.
    #[must_use]
    pub fn new_block_entity(&self, state: State) -> Option<&Compound> {
        self.block_entities[self.states[state as usize].0 as usize].as_ref()
    }

    /// The behaviour flags of a state.
    #[must_use]
    pub fn flags(&self, state: State) -> u64 {
        self.flags[state as usize]
    }

    /// Whether a state has the flag.
    #[must_use]
    pub fn has(&self, state: State, flag: u64) -> bool {
        self.flags[state as usize] & flag != 0
    }

    /// The value of a property, if the block has it.
    #[must_use]
    pub fn get(&self, state: State, property: &str) -> Option<&str> {
        let block = self.block(state);
        let at = block.properties.iter().position(|p| p.0 == property)?;
        let value = self.states[state as usize].1[at] as usize;
        Some(&block.properties[at].1[value])
    }

    /// Whether the block has the property.
    #[must_use]
    pub fn has_property(&self, state: State, property: &str) -> bool {
        self.block(state).properties.iter().any(|p| p.0 == property)
    }

    /// The state with one property changed; the same state if the block lacks the property or
    /// the value.
    #[must_use]
    pub fn with(&self, state: State, property: &str, value: &str) -> State {
        let block = self.block(state);
        let Some(at) = block.properties.iter().position(|p| p.0 == property) else {
            return state;
        };
        let Some(new) = block.properties[at].1.iter().position(|v| v == value) else {
            return state;
        };
        let mut values = self.states[state as usize].1.clone();
        values[at] = java::low_byte(new);
        let mut radix = 0;
        for (i, (_, all)) in block.properties.iter().enumerate() {
            radix = radix * all.len() + values[i] as usize;
        }
        block.ids[radix]
    }

    /// The state of a text form such as `minecraft:oak_log[axis=x]`; unnamed properties keep their
    /// defaults. `None` for an unknown block.
    #[must_use]
    pub fn parse(&self, text: &str) -> Option<State> {
        if let Some(&hit) = self.by_text.lock().ok()?.get(text) {
            return Some(hit);
        }
        let (name, props) = text
            .split_once('[')
            .map_or((text, ""), |(n, p)| (n, p.trim_end_matches(']')));
        let mut state = self.default_state(name)?;
        for pair in props.split(',').filter(|p| !p.is_empty()) {
            let (k, v) = pair.split_once('=')?;
            state = self.with(state, k, v);
        }
        self.by_text.lock().ok()?.insert(text.to_owned(), state);
        Some(state)
    }

    /// The text form of a state with every property, which [`Self::parse`] reads back.
    #[must_use]
    pub fn text(&self, state: State) -> String {
        let block = self.block(state);
        let pairs: Vec<String> = (block.properties.iter().zip(&self.states[state as usize].1))
            .map(|((key, all), &v)| format!("{key}={}", all[v as usize]))
            .collect();
        match pairs.join(",") {
            none if none.is_empty() => block.name.clone(),
            pairs => format!("{}[{pairs}]", block.name),
        }
    }
}

/// An entry of `block_entities.json`; `null` for a block with no block entity.
fn new_block_entity(entry: &Value) -> Result<Option<Compound>, DataError> {
    if entry.is_null() {
        return Ok(None);
    }
    match from_json(entry) {
        Some(Tag::Compound(data)) => Ok(Some(data)),
        _ => Err(DataError::invalid("block_entities.json")),
    }
}
