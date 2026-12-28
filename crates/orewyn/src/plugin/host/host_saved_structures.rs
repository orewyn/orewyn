//! The host contract `host:structures/saved`: a plugin reads the structures that structure
//! blocks saved ([ADR-0766](../../../docs/adr/ADR-0766-plugins-read-the-saved-structures.md)).
//!
//! It needs no world, so a job has it too.

use std::sync::Arc;

use wasmtime::component::LinkerInstance;

use crate::model::GameTests;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_vanilla::part;

/// Where the structure blocks of an instance save; `None` where they cannot.
pub(crate) type Saves = Option<Arc<dyn GameTests>>;

fn read(saves: &Saves, id: &str, offset: u64) -> Result<Vec<u8>, String> {
    // ponytail: each part reads the file again. A structure is small, so most are one part.
    // Upgrade path: the cache of `host:data-packs`, dropped when a block saves.
    match saves.as_ref().and_then(|s| s.saved_file(id)) {
        None => Ok(Vec::new()),
        Some(Ok(bytes)) => Ok(part(&bytes, offset)),
        Some(Err(why)) => Err(format!("`{id}`: {why}")),
    }
}

/// Defines `function` for one plugin. It only reads, so a decide handler may call it.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    saves: &Saves,
) -> wasmtime::Result<()> {
    let saves = saves.clone();
    def.func_wrap(function, move |_, (id, offset): (String, u64)| {
        let answered = read(&saves, &id, offset);
        Ok((answered.map_err(|why| failed(why).to_string()),))
    })
}
