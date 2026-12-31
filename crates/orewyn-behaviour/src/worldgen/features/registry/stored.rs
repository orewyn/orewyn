//! A registry as the prepared data file stores it: the reports' content, before tags and
//! packs ([ADR-2971](../../../../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).
//! The states and the names' index are not stored, because the state IDs of each block give them.

use std::collections::BTreeMap;

use orewyn_shared::nbt;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{BlockInfo, StateRegistry};
use crate::vanilla::worldgen::math::java;

#[derive(Serialize, Deserialize)]
struct Stored {
    blocks: Vec<StoredBlock>,
    flags: Vec<u64>,
}

#[derive(Serialize, Deserialize)]
struct StoredBlock {
    name: String,
    properties: Vec<(String, Vec<String>)>,
    ids: Vec<u32>,
    default: u32,
    classes: Vec<String>,
    /// The NBT of a new block entity.
    block_entity: Option<Vec<u8>>,
}

impl Serialize for StateRegistry {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let blocks = self.blocks.iter().zip(&self.classes);
        let blocks = blocks
            .zip(&self.block_entities)
            .map(|((block, classes), entity)| StoredBlock {
                name: block.name.clone(),
                properties: block.properties.clone(),
                ids: block.ids.clone(),
                default: block.default,
                classes: classes.clone(),
                block_entity: entity.as_ref().map(nbt::write),
            })
            .collect();
        let flags = self.flags.clone();
        Stored { blocks, flags }.serialize(to)
    }
}

/// The value index of each property at `radix`, the mixed radix index of a state in its block.
fn values(properties: &[(String, Vec<String>)], mut radix: usize) -> Vec<u8> {
    let mut values = vec![0; properties.len()];
    for (value, (_, all)) in values.iter_mut().zip(properties).rev() {
        let count = all.len().max(1);
        *value = java::low_byte(radix % count);
        radix /= count;
    }
    values
}

impl<'de> Deserialize<'de> for StateRegistry {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let stored = Stored::deserialize(from)?;
        let mut states = vec![(0, Vec::new()); stored.flags.len()];
        let mut blocks = Vec::with_capacity(stored.blocks.len());
        let mut classes = Vec::with_capacity(stored.blocks.len());
        let mut block_entities = Vec::with_capacity(stored.blocks.len());
        let mut by_name = BTreeMap::new();
        for (index, block) in stored.blocks.into_iter().enumerate() {
            let number = u32::try_from(index).map_err(D::Error::custom)?;
            for (radix, &id) in block.ids.iter().enumerate() {
                let state = states.get_mut(id as usize);
                let state = state.ok_or_else(|| D::Error::custom("a state without flags"))?;
                *state = (number, values(&block.properties, radix));
            }
            let entity = block.block_entity.map(|bytes| nbt::read(&bytes));
            block_entities.push(entity.transpose().map_err(D::Error::custom)?);
            classes.push(block.classes);
            by_name.insert(block.name.clone(), index);
            blocks.push(BlockInfo {
                name: block.name,
                properties: block.properties,
                ids: block.ids,
                default: block.default,
            });
        }
        Ok(Self {
            blocks,
            by_name,
            states,
            flags: stored.flags,
            classes,
            block_entities,
            by_text: std::sync::Mutex::default(),
        })
    }
}

/// Without the texts that [`StateRegistry::parse`] has seen.
impl PartialEq for StateRegistry {
    fn eq(&self, other: &Self) -> bool {
        self.blocks == other.blocks
            && self.by_name == other.by_name
            && self.states == other.states
            && self.flags == other.flags
            && self.classes == other.classes
            && self.block_entities == other.block_entities
    }
}
