//! What the world knows about a block that the engine does not: shapes and analog output.

use std::collections::BTreeMap;

use orewyn::vanilla::redstone::{PushReaction, Pushing};
use serde_json::Value;

/// The properties of a state, as vanilla answered them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fact {
    pub conductor: bool,
    /// Bit `6 * support + face`, with faces in the order of [`orewyn::vanilla::redstone::Direction::ALL`]
    /// and supports full, rigid, centre.
    pub sturdy: u32,
    pub analog: Option<u8>,
    pub instrument: u8,
    pub pushing: Pushing,
}

/// Facts by state text, with the block name as the fallback.
#[derive(Debug, Clone, Default)]
pub struct Facts(BTreeMap<String, Fact>);

impl Facts {
    pub fn insert(&mut self, state: &str, fact: Fact) {
        let name = state.split('[').next().unwrap_or(state).to_owned();
        self.0.entry(name).or_insert(fact);
        self.0.insert(state.to_owned(), fact);
    }

    /// Reads the `facts` object of a recording.
    pub fn from_json(value: &Value) -> Self {
        let mut facts = Self::default();
        for (state, f) in value.as_object().unwrap() {
            let analog = f["analog"].as_u64().map(|a| u8::try_from(a).unwrap());
            facts.insert(
                state,
                Fact {
                    conductor: f["conductor"].as_bool().unwrap(),
                    sturdy: u32::try_from(f["sturdy"].as_u64().unwrap()).unwrap(),
                    analog,
                    // Recorded before there were note blocks: a harp.
                    instrument: u8::try_from(f["instrument"].as_u64().unwrap_or_default()).unwrap(),
                    // The recordings of the block cases have none of these.
                    pushing: Pushing {
                        reaction: PushReaction::parse(f["push"].as_str().unwrap_or_default()),
                        fixed: f["fixed"].as_bool().unwrap_or_default(),
                        block_entity: f["entity"].as_bool().unwrap_or_default(),
                    },
                },
            );
        }
        facts
    }

    pub fn get(&self, state: &str) -> Fact {
        let name = state.split('[').next().unwrap_or(state);
        self.0
            .get(state)
            .or_else(|| self.0.get(name))
            .copied()
            .unwrap_or_default()
    }
}
