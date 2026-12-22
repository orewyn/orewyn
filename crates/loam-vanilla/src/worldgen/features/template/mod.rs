//! Structure templates (`StructureTemplate`), as features place them.

mod place;
mod processor;
mod rotation;
mod shapes;

use serde_json::Value;

pub(super) use place::{Placement, place};
pub(super) use processor::Processor;
pub(super) use rotation::Rotation;

use super::blockset::parse_state;
use super::library::Library;
use super::provider::bad;
use super::registry::{State, flag};
use crate::worldgen::data::DataError;

/// One block of a template, at a position relative to its low corner.
#[derive(Clone, Copy)]
struct Block {
    pos: [i32; 3],
    state: State,
}

/// A loaded structure template.
pub(super) struct Template {
    size: [i32; 3],
    /// In vanilla's order: full blocks, other blocks, block entities; each by y, x, z.
    blocks: Vec<Block>,
}

fn triple(v: &Value) -> Result<[i32; 3], DataError> {
    let at = |i: usize| {
        v[i].as_i64()
            .map(|n| n as i32)
            .ok_or_else(|| bad("template position"))
    };
    Ok([at(0)?, at(1)?, at(2)?])
}

impl Template {
    /// Reads the template `id`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub(super) fn load(lib: &Library, id: &str) -> Result<Self, DataError> {
        let json = lib.data().structure(id)?;
        let registry = &lib.shared.registry;
        let palette = json["palette"]
            .as_array()
            .ok_or_else(|| bad("template palette"))?
            .iter()
            .map(|s| parse_state(registry, s))
            .collect::<Result<Vec<_>, _>>()?;
        let mut blocks = Vec::new();
        for entry in json["blocks"].as_array().into_iter().flatten() {
            let state = entry["state"]
                .as_u64()
                .and_then(|i| palette.get(i as usize))
                .copied()
                .ok_or_else(|| bad("template state"))?;
            let block = Block {
                pos: triple(&entry["pos"])?,
                state,
            };
            let group = if entry.get("nbt").is_some() {
                2
            } else {
                u8::from(!registry.has(state, flag::FULL_COLLISION))
            };
            blocks.push((group, block));
        }
        blocks.sort_by_key(|(group, b)| (*group, b.pos[1], b.pos[0], b.pos[2]));
        Ok(Self {
            size: triple(&json["size"])?,
            blocks: blocks.into_iter().map(|(_, b)| b).collect(),
        })
    }

    /// The size before rotation.
    pub(super) fn size(&self) -> [i32; 3] {
        self.size
    }
}
