//! `host:players/nickname`.

use super::{Id, Import, handle};
use crate::plugin::host::host_api::failed;

/// `host:players/nickname`.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "get" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| row.nickname.clone())
                .map_err(failed)
        }),
        "set" => import.answer(|call, (p, name): (Id, Option<String>)| {
            let (worlds, by) = call.by();
            worlds.set_nickname(&by, handle(p), name).map_err(failed)
        }),
        _ => return None,
    })
}
