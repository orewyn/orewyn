//! `host:entities/write.restore`: saved entities as a plugin gives them.

use crate::kernel::{Sender, Worlds};
use crate::model::StructureEntity;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::failed;
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

pub(super) fn restore(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    at: [i32; 3],
    data: &[u8],
) -> Result<Value, ContractError> {
    let entities = entries(data).ok_or_else(|| failed("the entities are not valid".to_owned()))?;
    worlds
        .restore_entities(by, world, at, entities)
        .map(|()| Value::Unit)
        .map_err(failed)
}

/// The next `n` bytes.
fn take<'a>(data: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = data.split_at_checked(n)?;
    *data = rest;
    Some(head)
}

fn array<const N: usize>(data: &mut &[u8]) -> Option<[u8; N]> {
    take(data, N)?.try_into().ok()
}

fn entries(mut data: &[u8]) -> Option<Vec<StructureEntity>> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let mut pos = [0.0; 3];
        for v in &mut pos {
            *v = f64::from_le_bytes(array(&mut data)?);
        }
        let n = usize::from(u16::from_le_bytes(array(&mut data)?));
        let id = std::str::from_utf8(take(&mut data, n)?).ok()?;
        let n = usize::try_from(u32::from_le_bytes(array(&mut data)?)).ok()?;
        out.push(entry(pos, id, take(&mut data, n)?)?);
    }
    Some(out)
}

/// The entity as the reader of chunk data takes it, with `id` and `Pos` put back.
fn entry(pos: [f64; 3], id: &str, mut data: &[u8]) -> Option<StructureEntity> {
    let mut nbt = NbtCompound::decode_stored(&mut data).ok()?;
    let block = match nbt.get("block_pos") {
        Some(Nbt::IntArray(v)) => <[i32; 3]>::try_from(v.as_slice()).ok()?,
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        _ => pos.map(|v| v.floor() as i32),
    };
    nbt.insert("id", Nbt::String(id.to_owned()));
    let pos = NbtList::new(pos.map(Nbt::Double).into()).ok()?;
    nbt.insert("Pos", Nbt::List(pos));
    Some(StructureEntity {
        block,
        nbt: encode_to_vec(&nbt),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry at 1.5 2 -0.5 with a frame on the block 4 5 6.
    fn frame() -> Vec<u8> {
        let nbt = NbtCompound::default().with("block_pos", Nbt::IntArray(vec![4, 5, 6]));
        let data = encode_to_vec(&nbt);
        let id = b"minecraft:item_frame";
        let mut out = [1.5_f64, 2.0, -0.5].map(f64::to_le_bytes).concat();
        out.extend(20_u16.to_le_bytes());
        out.extend(id);
        out.extend(u32::try_from(data.len()).unwrap_or_default().to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn an_entry_becomes_an_entity_in_its_block_and_a_cut_one_is_refused() {
        let bytes = frame();
        let read = entries(&bytes).unwrap_or_default();
        assert_eq!(
            read.iter().map(|e| e.block).collect::<Vec<_>>(),
            [[4, 5, 6]]
        );
        for cut in 1..bytes.len() {
            assert!(entries(&bytes[..cut]).is_none(), "{cut}");
        }
    }
}
