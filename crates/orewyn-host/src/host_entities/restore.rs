//! `host:entities/write.restore` and `restore-tagged`: saved entities as a plugin gives them.

use crate::kernel::{Sender, Worlds};
use crate::model::SchematicEntity;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::ctx::Caller;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_worlds::done;

pub(super) fn restore(
    worlds: &Worlds,
    caller: &Caller,
    world: Handle,
    at: [i32; 3],
    data: &[u8],
    tag: Option<u32>,
) -> Result<Value, ContractError> {
    let entities = entries(data).ok_or_else(|| failed("the entities are not valid".to_owned()))?;
    // A block in the air lands and primed TNT explodes, which changes blocks.
    if !caller.changes_blocks && entities.iter().any(|e| changes_blocks(&e.id)) {
        let why = "placing a falling block or primed TNT needs the permission `host:blocks/write`";
        return Err(failed(why.to_owned()));
    }
    let by = Sender {
        plugin: &caller.plugin,
        call: caller.call,
    };
    done(worlds.restore_entities(&by, world, at, &entities, tag))
}

/// Whether an entity of this type changes blocks where it is placed.
fn changes_blocks(id: &str) -> bool {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    matches!(name, "falling_block" | "tnt")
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

fn entries(mut data: &[u8]) -> Option<Vec<SchematicEntity>> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let mut pos = [0.0; 3];
        for v in &mut pos {
            *v = f64::from_le_bytes(array(&mut data)?);
        }
        let n = usize::from(u16::from_le_bytes(array(&mut data)?));
        let id = std::str::from_utf8(take(&mut data, n)?).ok()?.to_owned();
        let n = usize::try_from(u32::from_le_bytes(array(&mut data)?)).ok()?;
        let data = take(&mut data, n)?.to_vec();
        out.push(SchematicEntity { pos, id, data });
    }
    Some(out)
}

#[cfg(test)]
#[expect(clippy::indexing_slicing, reason = "a test")]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_read_and_a_cut_one_is_refused() {
        let mut bytes = [1.5_f64, 2.0, -0.5].map(f64::to_le_bytes).concat();
        bytes.extend(13_u16.to_le_bytes());
        bytes.extend(b"minecraft:cow");
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend([10, 0]);
        let read = entries(&bytes).unwrap_or_default();
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].id, "minecraft:cow");
        for cut in 1..bytes.len() {
            assert!(entries(&bytes[..cut]).is_none(), "{cut}");
        }
    }
}
