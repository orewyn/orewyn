//! `host:mobs/ground`: what a block is. A mind asks for a block of every mob in every tick,
//! so the answer is a number that crosses with static types
//! ([ADR-3181](../../../../docs/adr/ADR-3181-a-mob-s-block-question-allocates-nothing.md)).

use super::{Id, Import, handle};
use crate::plugin::host::host_api::failed;

/// Defines `block`; `find-path` takes and gives bytes, which the typed calls cover.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "block" => import.answer(|call, (world, x, y, z): (Id, i32, i32, i32)| {
            let (worlds, _) = call.by();
            worlds
                .ground_block(handle(world), [x, y, z])
                .map_err(failed)
        }),
        _ => return None,
    })
}
