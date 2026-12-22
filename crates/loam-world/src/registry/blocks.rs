//! The block state registry, read from the vanilla block report (`blocks.json`).

use alloc::collections::BTreeMap;
#[cfg(feature = "report")]
use serde_json::Value;

use crate::prelude::*;

#[cfg(feature = "report")]
use crate::error::WorldError;
use crate::palette::ceil_log2;

/// One block state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateInfo {
    /// Index of the block in [`BlockRegistry::block_names`].
    pub block: u32,
    /// The properties of the state, sorted by name.
    pub properties: Vec<(String, String)>,
    /// Whether it is the default state of its block.
    pub default: bool,
}

/// Block states and their IDs. The ID of a state is the one in the report, which is the one that
/// the Java client uses, so the edge sends it unchanged.
///
/// `ponytail:` the neutral ID equals the Java ID. Upgrade path: a mapping table in the edge when
/// a second protocol variant arrives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRegistry {
    names: Vec<String>,
    by_name: BTreeMap<String, u32>,
    states: Vec<StateInfo>,
    by_block: Vec<Vec<u32>>,
    /// The [`AIR`] and [`FLUID`] bits of each state, so that asking costs one read.
    kinds: Vec<u8>,
}

const AIR: u8 = 1;
const FLUID: u8 = 2;

/// Blocks that hold water or lava in every state, though no property says so.
const ALWAYS_FLUID: [&str; 7] = [
    "minecraft:bubble_column",
    "minecraft:kelp",
    "minecraft:kelp_plant",
    "minecraft:lava",
    "minecraft:seagrass",
    "minecraft:tall_seagrass",
    "minecraft:water",
];

fn kind_of(name: &str, state: &StateInfo) -> u8 {
    let air = matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    );
    let waterlogged = state
        .properties
        .iter()
        .any(|(k, v)| k == "waterlogged" && v == "true");
    let fluid = waterlogged || ALWAYS_FLUID.contains(&name);
    (u8::from(air) * AIR) | (u8::from(fluid) * FLUID)
}

impl BlockRegistry {
    /// Reads the block report: an object of block names, each with `states` that have an `id`,
    /// an optional `default` flag and optional `properties`.
    ///
    /// # Errors
    ///
    /// Fails if the JSON has another shape, or the state IDs are not 0 to n-1 with no gaps.
    #[cfg(feature = "report")]
    pub fn from_report(json: &str) -> Result<Self, WorldError> {
        let bad = |m: &str| WorldError::Registry(m.to_owned());
        let root: Value =
            serde_json::from_str(json).map_err(|e| WorldError::Registry(e.to_string()))?;
        let blocks = root
            .as_object()
            .ok_or_else(|| bad("the report is not an object"))?;
        let mut names = Vec::new();
        let mut slots: BTreeMap<u32, StateInfo> = BTreeMap::new();
        for (name, block) in blocks {
            let block_index = u32::try_from(names.len()).map_err(|_| bad("too many blocks"))?;
            names.push(name.clone());
            let states = block["states"]
                .as_array()
                .ok_or_else(|| bad("a block has no `states`"))?;
            for s in states {
                let id = s["id"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| bad("a state has no `id`"))?;
                let mut properties: Vec<(String, String)> = s["properties"]
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_owned()))
                            .collect()
                    })
                    .unwrap_or_default();
                properties.sort();
                let info = StateInfo {
                    block: block_index,
                    properties,
                    default: s["default"].as_bool().unwrap_or(false),
                };
                if slots.insert(id, info).is_some() {
                    return Err(WorldError::Registry(format!("state ID {id} appears twice")));
                }
            }
        }
        let mut states = Vec::with_capacity(slots.len());
        for (want, (id, info)) in slots.into_iter().enumerate() {
            if u64::from(id) != want as u64 {
                return Err(WorldError::Registry(format!(
                    "state IDs have a gap before {id}"
                )));
            }
            states.push(info);
        }
        let mut by_block = vec![Vec::new(); names.len()];
        for (id, s) in states.iter().enumerate() {
            by_block[s.block as usize].push(u32::try_from(id).map_err(|_| bad("too many states"))?);
        }
        let by_name = names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), u32::try_from(i).unwrap_or(0)))
            .collect();
        let kinds = states
            .iter()
            .map(|s| kind_of(&names[s.block as usize], s))
            .collect();
        Ok(Self {
            names,
            by_name,
            states,
            by_block,
            kinds,
        })
    }

    /// The number of block states.
    #[must_use]
    pub fn state_count(&self) -> usize {
        self.states.len()
    }

    /// Block names in block order.
    #[must_use]
    pub fn block_names(&self) -> &[String] {
        &self.names
    }

    /// Bits of a global block state ID.
    #[must_use]
    pub fn global_bits(&self) -> u8 {
        ceil_log2(u32::try_from(self.states.len()).unwrap_or(u32::MAX))
    }

    /// The state with these properties, or the default state when `properties` is empty.
    #[must_use]
    pub fn state_id(&self, name: &str, properties: &[(&str, &str)]) -> Option<u32> {
        let block = *self.by_name.get(name)? as usize;
        let mut want: Vec<(&str, &str)> = properties.to_vec();
        want.sort_unstable();
        self.by_block.get(block)?.iter().copied().find(|id| {
            let s = &self.states[*id as usize];
            if want.is_empty() {
                s.default
            } else {
                s.properties.len() == want.len()
                    && s.properties
                        .iter()
                        .zip(&want)
                        .all(|(a, b)| a.0 == b.0 && a.1 == b.1)
            }
        })
    }

    /// The state with this ID.
    #[must_use]
    pub fn state(&self, id: u32) -> Option<&StateInfo> {
        self.states.get(id as usize)
    }

    /// The name of the block of a state.
    #[must_use]
    pub fn block_name(&self, id: u32) -> Option<&str> {
        let s = self.state(id)?;
        self.names.get(s.block as usize).map(String::as_str)
    }

    /// Whether a state is air: `air`, `cave_air` or `void_air`.
    #[must_use]
    pub fn is_air(&self, id: u32) -> bool {
        self.kind(id) & AIR != 0
    }

    /// Whether a state holds water or lava, as vanilla's fluid state says.
    #[must_use]
    pub fn is_fluid(&self, id: u32) -> bool {
        self.kind(id) & FLUID != 0
    }

    fn kind(&self, id: u32) -> u8 {
        self.kinds.get(id as usize).copied().unwrap_or(0)
    }
}
