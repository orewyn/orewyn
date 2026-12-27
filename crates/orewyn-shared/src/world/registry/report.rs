//! Reading the vanilla block report block by block.
//!
//! The report is 8 MB of JSON. As a tree of JSON values it takes ten times that, which the process
//! then keeps. So the states go straight into the registry's own form.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::sync::Arc;
use core::fmt;

use serde::Deserialize;
use serde::de::{Deserializer, Error, MapAccess, Visitor};

use super::blocks::{Properties, StateInfo};
use crate::world::prelude::*;

/// The blocks of a report: their names in file order, and the states by ID.
#[derive(Default)]
pub(super) struct Report {
    pub names: Vec<String>,
    pub slots: BTreeMap<u32, StateInfo>,
}

#[derive(Deserialize)]
struct Block {
    states: Vec<State>,
}

#[derive(Deserialize)]
struct State {
    id: u32,
    #[serde(default)]
    default: bool,
    #[serde(default)]
    properties: BTreeMap<String, String>,
}

impl<'de> Deserialize<'de> for Report {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_map(Blocks)
    }
}

/// The texts and property lists seen so far, so that each is stored once.
#[derive(Default)]
struct Interner {
    texts: BTreeSet<Arc<str>>,
    lists: BTreeSet<Properties>,
}

impl Interner {
    fn text(&mut self, text: String) -> Arc<str> {
        if let Some(known) = self.texts.get(text.as_str()) {
            return Arc::clone(known);
        }
        let new: Arc<str> = Arc::from(text);
        self.texts.insert(Arc::clone(&new));
        new
    }

    /// The shared list of these properties. A map gives them sorted by name.
    fn list(&mut self, properties: BTreeMap<String, String>) -> Properties {
        let list: Vec<(Arc<str>, Arc<str>)> = properties
            .into_iter()
            .map(|(k, v)| (self.text(k), self.text(v)))
            .collect();
        if let Some(known) = self.lists.get(list.as_slice()) {
            return Arc::clone(known);
        }
        let new: Properties = Arc::from(list);
        self.lists.insert(Arc::clone(&new));
        new
    }
}

struct Blocks;

impl<'de> Visitor<'de> for Blocks {
    type Value = Report;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object of blocks, each with its `states`")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Report, A::Error> {
        let mut out = Report::default();
        let mut seen = Interner::default();
        while let Some((name, Block { states })) = map.next_entry::<String, Block>()? {
            let block =
                u32::try_from(out.names.len()).map_err(|_| Error::custom("too many blocks"))?;
            out.names.push(name);
            for s in states {
                let info = StateInfo {
                    block,
                    properties: seen.list(s.properties),
                    default: s.default,
                };
                if out.slots.insert(s.id, info).is_some() {
                    return Err(Error::custom(format!("state ID {} appears twice", s.id)));
                }
            }
        }
        Ok(out)
    }
}
