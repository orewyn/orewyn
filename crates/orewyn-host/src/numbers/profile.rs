//! `host:players/nickname` and `host:players/skin`.

use super::{Id, Import, handle};
use crate::kernel::ClientRow;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_npcs::signed_skin;

/// `host:players/nickname`.
pub(super) fn nickname(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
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

/// `host:players/skin`.
pub(super) fn skin(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "get" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            let skin = |row: &ClientRow| {
                let skin = row.shown_skin.as_ref();
                skin.map(|s| format!("{} {}", s.value, s.signature))
            };
            worlds.with_client(handle(p), skin).map_err(failed)
        }),
        "set" => import.answer(|call, (p, skin): (Id, Option<String>)| {
            let skin = skin.as_deref().map(signed_skin).transpose()?;
            let (worlds, by) = call.by();
            worlds.set_skin(&by, handle(p), skin).map_err(failed)
        }),
        _ => return None,
    })
}
