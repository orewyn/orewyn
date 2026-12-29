//! A paletted container as chunk NBT stores it: a palette and packed indices.

use orewyn_shared::world::palette::ceil_log2;
use orewyn_shared::world::{PalettedContainer, Strategy, pack};

use super::{WireView, list, longs, named};
use crate::convert::{Registries, bad};
use crate::error::AnvilError;
use crate::wire::nbt::{tag, write_string};

/// The fewest bits of a block state palette index in chunk NBT.
const MIN_BLOCK_BITS: u8 = 4;

/// Bits for each index of a palette of `len` entries.
pub(crate) fn bits_for(strategy: Strategy, len: usize) -> u8 {
    let bits = ceil_log2(u32::try_from(len).unwrap_or(u32::MAX));
    match strategy {
        Strategy::Blocks { .. } => bits.max(MIN_BLOCK_BITS),
        Strategy::Biomes { .. } => bits.max(1),
    }
}

/// Writes `{palette, data}` under `name`. The palette lists the values in the order of their
/// first entry, so the same container gives the same bytes.
pub(super) fn write(
    out: &mut Vec<u8>,
    name: &str,
    container: &PalettedContainer,
    reg: &Registries,
) -> Result<(), AnvilError> {
    let strategy = container.strategy();
    named(out, tag::COMPOUND, name);
    // One value, as most sections of the sky and every biome of a flat world: nothing to count.
    if let WireView::Single(value) = container.wire() {
        entries(out, strategy, &[value], reg)?;
    } else {
        let (palette, indices) = container.first_seen();
        entries(out, strategy, &palette, reg)?;
        if palette.len() > 1 {
            let words = pack(bits_for(strategy, palette.len()), &indices);
            longs(out, "data", &words);
        }
    }
    out.push(tag::END);
    Ok(())
}

/// The `palette` list.
fn entries(
    out: &mut Vec<u8>,
    strategy: Strategy,
    ids: &[u32],
    reg: &Registries,
) -> Result<(), AnvilError> {
    match strategy {
        Strategy::Blocks { .. } => blocks(out, ids, reg),
        Strategy::Biomes { .. } => {
            list(out, "palette", tag::STRING, ids.len());
            for &id in ids {
                let name = reg.biomes.name(id).ok_or_else(|| {
                    bad("a palette", format!("biome {id} is not in the registry"))
                })?;
                write_string(name, out);
            }
            Ok(())
        }
    }
}

/// Block states in vanilla's form: bare names, unless one of them has properties.
fn blocks(out: &mut Vec<u8>, ids: &[u32], reg: &Registries) -> Result<(), AnvilError> {
    let state = |id: u32| {
        let found = reg.blocks.state(id).zip(reg.blocks.block_name(id));
        found.ok_or_else(|| {
            bad(
                "a palette",
                format!("block state {id} is not in the registry"),
            )
        })
    };
    let mut plain = true;
    for &id in ids {
        plain &= state(id)?.0.properties.is_empty();
    }
    let element = if plain { tag::STRING } else { tag::COMPOUND };
    list(out, "palette", element, ids.len());
    for &id in ids {
        let (info, name) = state(id)?;
        if plain {
            write_string(name, out);
            continue;
        }
        let bare = info.properties.is_empty();
        named(out, tag::STRING, if bare { "" } else { "id" });
        write_string(name, out);
        if !bare {
            named(out, tag::COMPOUND, "properties");
            for (key, value) in info.pairs() {
                named(out, tag::STRING, key);
                write_string(value, out);
            }
            out.push(tag::END);
        }
        out.push(tag::END);
    }
    Ok(())
}
