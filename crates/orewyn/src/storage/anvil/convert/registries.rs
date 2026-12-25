//! The block and biome names of chunk NBT, and the IDs of the chunk model.

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Formats, Strategy};

use super::bad;
use crate::storage::anvil::error::AnvilError;

/// The registries that turn names into IDs and back.
#[derive(Debug, Clone)]
pub struct Registries {
    /// Block states.
    pub blocks: BlockRegistry,
    /// Biomes.
    pub biomes: BiomeRegistry,
}

impl Registries {
    /// How containers store values for these registries.
    #[must_use]
    pub fn formats(&self) -> Formats {
        Formats {
            blocks: Strategy::Blocks {
                global_bits: self.blocks.global_bits(),
            },
            biomes: Strategy::Biomes {
                global_bits: self.biomes.global_bits(),
            },
        }
    }

    pub(super) fn block_state(&self, entry: &Nbt, what: &str) -> Result<u32, AnvilError> {
        block_state(&self.blocks, entry, what)
    }

    pub(super) fn block_palette(&self, ids: &[u32]) -> Result<Vec<Nbt>, AnvilError> {
        block_palette(&self.blocks, ids)
    }

    pub(super) fn biome(&self, entry: &Nbt, what: &str) -> Result<u32, AnvilError> {
        let name = entry
            .as_str()
            .ok_or_else(|| bad(what, "a biome is not text"))?;
        self.biomes
            .id(name)
            .ok_or_else(|| bad(what, format!("unknown biome {name}")))
    }

    pub(super) fn biome_nbt(&self, id: u32) -> Result<Nbt, AnvilError> {
        self.biomes
            .name(id)
            .map(|n| Nbt::String(n.to_owned()))
            .ok_or_else(|| bad("a palette", format!("biome {id} is not in the registry")))
    }
}

/// The ID of a palette entry. 26.4.1 writes a bare name for a state with no
/// properties; in a palette that also has states with properties it writes
/// `{"": name}`, and `{id, properties}` for the others. Older `{Name, Properties}`
/// is read too.
pub(in crate::storage::anvil) fn block_state(
    blocks: &BlockRegistry,
    entry: &Nbt,
    what: &str,
) -> Result<u32, AnvilError> {
    let (name, props) = match entry {
        Nbt::String(name) => (name.as_str(), None),
        Nbt::Compound(c) => {
            let name = ["", "id", "Name"]
                .iter()
                .find_map(|k| c.get(k).and_then(Nbt::as_str))
                .ok_or_else(|| bad(what, "a block state has no name"))?;
            let props = ["properties", "Properties"]
                .iter()
                .find_map(|k| c.get(k).and_then(Nbt::as_compound));
            (name, props)
        }
        _ => return Err(bad(what, "a block state is not a name or a compound")),
    };
    let mut list: Vec<(&str, &str)> = Vec::new();
    for (k, v) in props.into_iter().flat_map(NbtCompound::iter) {
        let v = v
            .as_str()
            .ok_or_else(|| bad(what, format!("property {k} of {name} is not text")))?;
        list.push((k, v));
    }
    blocks
        .state_id_or_default(name, &list)
        .ok_or_else(|| bad(what, format!("unknown block state {name} {list:?}")))
}

/// The palette entries for these states, in vanilla's form.
pub(super) fn block_palette(blocks: &BlockRegistry, ids: &[u32]) -> Result<Vec<Nbt>, AnvilError> {
    let mut named = Vec::new();
    for id in ids {
        let (state, name) = blocks
            .state(*id)
            .zip(blocks.block_name(*id))
            .ok_or_else(|| {
                bad(
                    "a palette",
                    format!("block state {id} is not in the registry"),
                )
            })?;
        named.push((name, &state.properties));
    }
    let plain = named.iter().all(|(_, p)| p.is_empty());
    Ok(named
        .into_iter()
        .map(|(name, props)| {
            let name = Nbt::String(name.to_owned());
            if plain {
                return name;
            }
            if props.is_empty() {
                return Nbt::Compound(NbtCompound::new().with("", name));
            }
            let mut p = NbtCompound::new();
            for (k, v) in props.iter() {
                p.insert(k.to_string(), Nbt::String(v.to_string()));
            }
            Nbt::Compound(
                NbtCompound::new()
                    .with("id", name)
                    .with("properties", Nbt::Compound(p)),
            )
        })
        .collect())
}
