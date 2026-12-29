//! Structure templates (`StructureTemplate`), as features and structure pieces place them.

mod edges;
mod entity;
mod place;
mod placed_entities;
mod processor;
mod settings;
mod shapes;

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use orewyn_shared::world::tag::from_json;
use orewyn_shared::world::{Compound, Tag};
use serde_json::Value;

pub(super) use place::place;
pub(super) use processor::{Processor, parse_processors};
pub(super) use settings::{PlaceRandom, Placement};

use super::blockset::parse_state;
use super::library::Library;
use super::provider::bad;
use super::registry::{State, flag};
use crate::vanilla::worldgen::data::DataError;

/// One block of a template, at a position relative to its low corner.
#[derive(Clone)]
struct Block {
    pos: [i32; 3],
    state: State,
    /// The data of its block entity, or of a jigsaw or structure block.
    nbt: Option<Arc<Compound>>,
}

/// A loaded structure template.
pub(super) struct Template {
    size: [i32; 3],
    /// The variants of the blocks; most templates have one. Each is in vanilla's order: full
    /// blocks, other blocks, block entities; each by y, x, z.
    palettes: Vec<Vec<Block>>,
    /// The entities that Orewyn has in templates: armour stands.
    entities: Vec<placed_entities::Entity>,
}

fn triple(v: &Value) -> Result<[i32; 3], DataError> {
    let at = |i: usize| {
        v[i].as_i64()
            .map(java::l2i)
            .ok_or_else(|| bad("template position"))
    };
    Ok([at(0)?, at(1)?, at(2)?])
}

/// The blocks of one palette, sorted as vanilla places them.
fn blocks(lib: &Library, json: &Value, palette: &Value) -> Result<Vec<Block>, DataError> {
    let registry = &lib.shared.registry;
    let states = palette
        .as_array()
        .ok_or_else(|| bad("template palette"))?
        .iter()
        .map(|s| parse_state(registry, s))
        .collect::<Result<Vec<_>, _>>()?;
    let mut blocks = Vec::new();
    for entry in json["blocks"].as_array().into_iter().flatten() {
        let state = entry["state"]
            .as_u64()
            .and_then(|i| states.get(java::wide_index(i)))
            .copied()
            .ok_or_else(|| bad("template state"))?;
        let nbt = match entry.get("nbt") {
            Some(nbt) => match from_json(nbt) {
                Some(Tag::Compound(c)) => Some(Arc::new(c)),
                _ => return Err(bad("template block data")),
            },
            None => None,
        };
        let group = if nbt.is_some() {
            2
        } else {
            u8::from(!registry.has(state, flag::FULL_COLLISION))
        };
        let pos = triple(&entry["pos"])?;
        blocks.push((group, Block { pos, state, nbt }));
    }
    blocks.sort_by_key(|(group, b)| (*group, b.pos[1], b.pos[0], b.pos[2]));
    Ok(blocks.into_iter().map(|(_, b)| b).collect())
}

impl Template {
    /// Reads the template `id`. A template that the jar lacks places nothing, as vanilla does: its
    /// own pools name a few.
    ///
    /// # Errors
    /// When the data is malformed.
    pub(super) fn load(lib: &Library, id: &str) -> Result<Self, DataError> {
        let json = match lib.data().structure(id) {
            Err(DataError::Read { source, .. })
                if source.kind() == std::io::ErrorKind::NotFound =>
            {
                return Ok(Self {
                    size: [0; 3],
                    palettes: Vec::new(),
                    entities: Vec::new(),
                });
            }
            read => read?,
        };
        let palettes = match json["palettes"].as_array() {
            Some(many) => many.iter().map(|p| blocks(lib, &json, p)).collect(),
            None => blocks(lib, &json, &json["palette"]).map(|b| vec![b]),
        }?;
        Ok(Self {
            size: triple(&json["size"])?,
            palettes,
            entities: placed_entities::parse(&json)?,
        })
    }

    /// The size before rotation.
    pub(super) fn size(&self) -> [i32; 3] {
        self.size
    }
}
