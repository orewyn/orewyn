//! The exit of an end gateway, which is in its block entity.

use alloc::string::String;
use alloc::vec::Vec;

use super::BlockEntity;
use crate::BlockPos;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::nbt::{self, Tag};

impl Ctx {
    /// Sets where the end gateway at `gateway` leads, at the end of the tick. With `exact`,
    /// a traveller comes out at `exit`. Without it, a traveller comes out on the highest
    /// block near `exit`. What waits at the gateway goes through, and the exit is saved with
    /// the gateway. Needs `host:blocks/read` and `host:blocks/write`.
    ///
    /// # Errors
    ///
    /// When the world handle is stale or a permission is missing.
    pub fn set_gateway_exit(
        &mut self,
        world: WorldHandle,
        gateway: impl Into<BlockPos>,
        exit: impl Into<BlockPos>,
        exact: bool,
    ) -> Result<(), Error> {
        let gateway = gateway.into();
        let exit = exit.into();
        let old = self.block_entities(world, &[[gateway.x >> 4, gateway.z >> 4]])?;
        let old = old.into_iter().find(|e| e.at == gateway);
        let nbt = with_exit(
            old.as_ref().map(|e| e.nbt.as_slice()),
            [exit.x, exit.y, exit.z],
            exact,
        );
        self.set_block_entities(world, &[BlockEntity { at: gateway, nbt }])
    }
}

/// The block entity of a gateway that leads to `exit`, which keeps the rest of `old`. It is
/// network NBT: a compound without a name.
fn with_exit(old: Option<&[u8]>, exit: [i32; 3], exact: bool) -> Vec<u8> {
    let mut entries = match old.map(nbt::read_unnamed) {
        Some(Ok(Tag::Compound(entries))) => entries,
        _ => Vec::new(),
    };
    for (name, value) in [
        ("id", Tag::String("minecraft:end_gateway".into())),
        ("exit_portal", Tag::Ints(exit.to_vec())),
        ("ExactTeleport", Tag::Byte(i8::from(exact))),
    ] {
        entries.retain(|(n, _)| n != name);
        entries.push((String::from(name), value));
    }
    let mut out = Vec::from([10]);
    nbt::write_payload(&Tag::Compound(entries), &mut out);
    out
}
