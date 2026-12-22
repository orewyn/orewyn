//! Reading the vanilla block report block by block.
//!
//! The report is 8 MB of JSON. As a tree of JSON values it takes ten times that, which the
//! process then keeps, so the states go straight into the registry's own form.

use alloc::collections::BTreeMap;
use core::fmt;

use serde::Deserialize;
use serde::de::{Deserializer, Error, MapAccess, Visitor};

use super::blocks::StateInfo;
use crate::prelude::*;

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

struct Blocks;

impl<'de> Visitor<'de> for Blocks {
    type Value = Report;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object of blocks, each with its `states`")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Report, A::Error> {
        let mut out = Report::default();
        while let Some((name, Block { states })) = map.next_entry::<String, Block>()? {
            let block =
                u32::try_from(out.names.len()).map_err(|_| Error::custom("too many blocks"))?;
            out.names.push(name);
            for s in states {
                // A map gives the properties sorted by name.
                let info = StateInfo {
                    block,
                    properties: s.properties.into_iter().collect(),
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
