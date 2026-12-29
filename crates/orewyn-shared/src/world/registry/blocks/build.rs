//! The tables of a registry from its names and states.

use alloc::sync::Arc;

use super::{AIR, BlockRegistry, FLUID, StateInfo, Tables};
use crate::world::error::WorldError;
use crate::world::prelude::*;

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
    let waterlogged = state.pairs().any(|pair| pair == ("waterlogged", "true"));
    let fluid = waterlogged || ALWAYS_FLUID.contains(&name);
    (u8::from(air) * AIR) | (u8::from(fluid) * FLUID)
}

impl BlockRegistry {
    /// The registry of these blocks and of their states in the order of their IDs.
    ///
    /// # Errors
    ///
    /// Fails if a state names a block that is not there, or there are too many states.
    pub(super) fn from_states(
        names: Vec<String>,
        states: Vec<StateInfo>,
    ) -> Result<Self, WorldError> {
        let bad = |m: &str| WorldError::Registry(m.to_owned());
        let mut by_block = vec![Vec::new(); names.len()];
        let mut kinds = Vec::with_capacity(states.len());
        for (id, state) in states.iter().enumerate() {
            let block = state.block as usize;
            let (Some(name), Some(of_block)) = (names.get(block), by_block.get_mut(block)) else {
                return Err(bad("a state of no block"));
            };
            of_block.push(u32::try_from(id).map_err(|_| bad("too many states"))?);
            kinds.push(kind_of(name, state));
        }
        let by_name = names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), u32::try_from(i).unwrap_or(0)))
            .collect();
        Ok(Self {
            entities: Arc::default(),
            inner: Arc::new(Tables {
                names,
                by_name,
                states,
                by_block,
                kinds,
            }),
        })
    }
}
