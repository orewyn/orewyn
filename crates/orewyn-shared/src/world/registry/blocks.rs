//! The block state registry, read from the vanilla block report (`blocks.json`).

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use crate::world::prelude::*;

#[cfg(feature = "report")]
use crate::world::error::WorldError;
use crate::world::palette::ceil_log2;
#[cfg(feature = "report")]
use crate::world::registry::report::Report;

/// The properties of a block state as name and value, sorted by name. States with equal
/// properties share one list, and every name and value is stored once: the report has 37,840
/// states, 6,496 distinct lists and 238 distinct texts
/// ([ADR-0186](../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
pub type Properties = Arc<[(Arc<str>, Arc<str>)]>;

/// One block state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateInfo {
    /// Index of the block in [`BlockRegistry::block_names`].
    pub block: u32,
    /// The properties of the state.
    pub properties: Properties,
    /// Whether it is the default state of its block.
    pub default: bool,
}

impl StateInfo {
    /// The properties as name and value, sorted by name.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.properties.iter().map(|(k, v)| (&**k, &**v))
    }
}

/// Block states and their IDs. The ID of a state is the one in the report, which is the one that
/// the Java client uses, so the edge sends it unchanged.
///
/// `ponytail:` the neutral ID equals the Java ID. Upgrade path: a mapping table in the edge when
/// a second protocol variant arrives.
///
/// A clone shares the tables, so every world, codec and generator holds the same one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRegistry {
    inner: Arc<Tables>,
    /// The protocol ID of each block entity type, by name. Empty unless a server sets it.
    block_entity_types: Arc<BTreeMap<String, i32>>,
}

#[derive(Debug, PartialEq, Eq)]
struct Tables {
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
#[cfg(feature = "report")]
const ALWAYS_FLUID: [&str; 7] = [
    "minecraft:bubble_column",
    "minecraft:kelp",
    "minecraft:kelp_plant",
    "minecraft:lava",
    "minecraft:seagrass",
    "minecraft:tall_seagrass",
    "minecraft:water",
];

#[cfg(feature = "report")]
fn kind_of(name: &str, state: &StateInfo) -> u8 {
    let air = matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    );
    let waterlogged = state.pairs().any(|pair| pair == ("waterlogged", "true"));
    let fluid = waterlogged || ALWAYS_FLUID.contains(&name);
    (u8::from(air) * AIR) | (u8::from(fluid) * FLUID)
}

impl BlockRegistry {
    /// Sets the protocol ID of each block entity type, which a chunk packet names.
    #[must_use]
    pub fn with_block_entity_types(mut self, types: BTreeMap<String, i32>) -> Self {
        self.block_entity_types = Arc::new(types);
        self
    }

    /// The protocol ID of a block entity type, such as `minecraft:chest`.
    #[must_use]
    pub fn block_entity_type(&self, name: &str) -> Option<i32> {
        self.block_entity_types.get(name).copied()
    }

    /// Reads the block report: an object of block names, each with `states` that have an `id`,
    /// an optional `default` flag and optional `properties`.
    ///
    /// # Errors
    ///
    /// Fails if the JSON has another shape, or the state IDs are not 0 to n-1 with no gaps.
    #[cfg(feature = "report")]
    pub fn from_report(json: &str) -> Result<Self, WorldError> {
        let bad = |m: &str| WorldError::Registry(m.to_owned());
        let Report { names, slots } =
            serde_json::from_str(json).map_err(|e| WorldError::Registry(e.to_string()))?;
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
            block_entity_types: Arc::default(),
            inner: Arc::new(Tables {
                names,
                by_name,
                states,
                by_block,
                kinds,
            }),
        })
    }

    /// The number of block states.
    #[must_use]
    pub fn state_count(&self) -> usize {
        self.inner.states.len()
    }

    /// Block names in block order.
    #[must_use]
    pub fn block_names(&self) -> &[String] {
        &self.inner.names
    }

    /// Bits of a global block state ID.
    #[must_use]
    pub fn global_bits(&self) -> u8 {
        ceil_log2(u32::try_from(self.inner.states.len()).unwrap_or(u32::MAX))
    }

    /// The state with these properties, or the default state when `properties` is empty.
    #[must_use]
    pub fn state_id(&self, name: &str, properties: &[(&str, &str)]) -> Option<u32> {
        let block = *self.inner.by_name.get(name)? as usize;
        let mut want: Vec<(&str, &str)> = properties.to_vec();
        want.sort_unstable();
        self.inner.by_block.get(block)?.iter().copied().find(|id| {
            let s = &self.inner.states[*id as usize];
            if want.is_empty() {
                s.default
            } else {
                s.properties.len() == want.len() && s.pairs().eq(want.iter().copied())
            }
        })
    }

    /// As [`Self::state_id`], but as vanilla reads a stored state: a property that is not
    /// given keeps the default of the block, and one that the block lacks is ignored.
    #[must_use]
    pub fn state_id_or_default(&self, name: &str, properties: &[(&str, &str)]) -> Option<u32> {
        let default = self.state_id(name, &[])?;
        let merged: Vec<(&str, &str)> = self
            .state(default)?
            .pairs()
            .map(|(key, value)| {
                let given = properties.iter().find(|(k, _)| *k == key);
                (key, given.map_or(value, |(_, v)| *v))
            })
            .collect();
        if merged.is_empty() {
            return Some(default);
        }
        self.state_id(name, &merged)
    }

    /// The state with this ID.
    #[must_use]
    pub fn state(&self, id: u32) -> Option<&StateInfo> {
        self.inner.states.get(id as usize)
    }

    /// The name of the block of a state.
    #[must_use]
    pub fn block_name(&self, id: u32) -> Option<&str> {
        let s = self.state(id)?;
        self.inner.names.get(s.block as usize).map(String::as_str)
    }

    /// A state written as `minecraft:oak_log[axis=y]`, or the block name alone when it has no
    /// properties.
    #[must_use]
    pub fn state_string(&self, id: u32) -> Option<String> {
        let name = self.block_name(id)?;
        let pairs: Vec<String> = self
            .state(id)?
            .pairs()
            .map(|(k, v)| alloc::format!("{k}={v}"))
            .collect();
        Some(if pairs.is_empty() {
            name.to_owned()
        } else {
            alloc::format!("{name}[{}]", pairs.join(","))
        })
    }

    /// Whether a state is air: `air`, `cave_air` or `void_air`.
    #[must_use]
    pub fn is_air(&self, id: u32) -> bool {
        self.kind(id) & AIR != 0
    }

    /// Whether a state holds water or lava (vanilla's `!getFluidState().isEmpty()`): the
    /// liquids, the blocks that only exist in water, and every waterlogged state.
    #[must_use]
    pub fn is_fluid(&self, id: u32) -> bool {
        self.kind(id) & FLUID != 0
    }

    fn kind(&self, id: u32) -> u8 {
        self.inner.kinds.get(id as usize).copied().unwrap_or(0)
    }
}
