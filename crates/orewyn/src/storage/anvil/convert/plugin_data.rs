//! What plugins store on a chunk and its blocks, under the chunk's `orewyn:data`
//! ([ADR-0424](../../../../../../docs/adr/ADR-0424-data-that-plugins-store.md)).

use std::collections::BTreeMap;

use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::BlockPos;

use super::bad;
use crate::storage::anvil::error::AnvilError;

pub(super) const KEY: &str = "orewyn:data";

type Data = BTreeMap<Option<BlockPos>, Vec<u8>>;

pub(super) fn read(nbt: Option<&Nbt>, what: &str) -> Result<Data, AnvilError> {
    let mut out = Data::new();
    let Some(data) = nbt.and_then(Nbt::as_compound) else {
        return Ok(out);
    };
    if let Some(chunk) = data.get("chunk").and_then(Nbt::as_compound) {
        out.insert(None, encode_to_vec(chunk));
    }
    let Some(Nbt::List(blocks)) = data.get("blocks") else {
        return Ok(out);
    };
    for item in blocks.items() {
        let wrong = || bad(what, "the plugin data of a block is incomplete");
        let block = item.as_compound().ok_or_else(wrong)?;
        let axis = |name: &str| match block.get(name) {
            Some(Nbt::Int(v)) => Ok(*v),
            _ => Err(wrong()),
        };
        let pos = BlockPos {
            x: axis("x")?,
            y: axis("y")?,
            z: axis("z")?,
        };
        let values = block.get("data").and_then(Nbt::as_compound);
        out.insert(Some(pos), encode_to_vec(values.ok_or_else(wrong)?));
    }
    Ok(out)
}

pub(super) fn write(data: &Data, out: &mut NbtCompound, what: &str) -> Result<(), AnvilError> {
    if data.is_empty() {
        return Ok(());
    }
    let mut saved = NbtCompound::new();
    let mut blocks = Vec::new();
    for (pos, bytes) in data {
        let values = NbtCompound::decode_stored(&mut bytes.as_slice())
            .map_err(|e| bad(what, format!("plugin data: {e}")))?;
        match pos {
            None => saved.insert("chunk", Nbt::Compound(values)),
            Some(at) => blocks.push(Nbt::Compound(
                NbtCompound::new()
                    .with("x", Nbt::Int(at.x))
                    .with("y", Nbt::Int(at.y))
                    .with("z", Nbt::Int(at.z))
                    .with("data", Nbt::Compound(values)),
            )),
        }
    }
    if !blocks.is_empty() {
        let list = NbtList::new(blocks).map_err(|e| bad(what, e.to_string()))?;
        saved.insert("blocks", Nbt::List(list));
    }
    out.insert(KEY, Nbt::Compound(saved));
    Ok(())
}
