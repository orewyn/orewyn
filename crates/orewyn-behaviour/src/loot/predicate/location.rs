//! `LocationPredicate` and `BlockPredicate`.

use serde_json::Value;

use crate::vanilla::loot::context::{BlockState, LootWorld};
use crate::vanilla::loot::data::{LootData, Registry};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json::{self, Fields};

/// Blocks by ID and exact property values.
#[derive(Clone, Debug)]
pub(crate) struct BlockPredicate {
    blocks: Option<Vec<Id>>,
    state: Vec<(String, String)>,
}

impl BlockPredicate {
    /// Reads `blocks` and `state` out of `fields`.
    pub(crate) fn take(fields: &mut Fields<'_>, data: &LootData) -> Result<Self, LootError> {
        let at = fields.at;
        let blocks = fields.take("blocks");
        let blocks = blocks
            .map(|v| data.tags.members(Registry::Block, v, at))
            .transpose()?;
        let mut state = Vec::new();
        if let Some(properties) = fields.take("state") {
            let properties = properties.as_object();
            for (name, value) in properties.into_iter().flatten() {
                state.push((name.clone(), json::string(value, at)?.to_owned()));
            }
        }
        Ok(Self { blocks, state })
    }

    pub(crate) fn test(&self, block: BlockState<'_>) -> bool {
        let blocks = self.blocks.as_ref();
        blocks.is_none_or(|b| b.iter().any(|b| **b == *block.block))
            && self
                .state
                .iter()
                .all(|(name, value)| block.property(name) == Some(value))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct LocationPredicate {
    biomes: Option<Vec<Id>>,
    block: Option<BlockPredicate>,
}

impl LocationPredicate {
    pub(crate) fn parse(value: &Value, data: &LootData, at: &str) -> Result<Self, LootError> {
        let mut fields = Fields::new(value, at)?;
        let biomes = match fields.take("biomes") {
            None => None,
            Some(list) if list.is_array() => Some(
                json::array(list, at)?
                    .iter()
                    .map(|b| json::string(b, at).map(id))
                    .collect::<Result<_, _>>()?,
            ),
            // ponytail: no biome tags, no vanilla table names one. Upgrade path:
            // add the biome registry to `Registry`.
            Some(one) => Some(vec![id(json::string(one, at)?)]),
        };
        let block = match fields.take("block") {
            None => None,
            Some(value) => {
                let mut block = Fields::new(value, at)?;
                let parsed = BlockPredicate::take(&mut block, data)?;
                block.finish()?;
                Some(parsed)
            }
        };
        fields.finish()?;
        Ok(Self { biomes, block })
    }

    pub(crate) fn test(&self, world: &dyn LootWorld, offset: [i32; 3]) -> bool {
        let biome_fits = self.biomes.as_ref().is_none_or(|biomes| {
            let here = world.biome(offset);
            here.is_some_and(|h| biomes.iter().any(|b| **b == *h))
        });
        biome_fits
            && self
                .block
                .as_ref()
                .is_none_or(|p| world.block(offset).is_some_and(|b| p.test(b)))
    }
}
