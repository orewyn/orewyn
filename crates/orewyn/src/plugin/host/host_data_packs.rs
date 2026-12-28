//! The host contract `host:data-packs/files`: a plugin reads the files of the data packs
//! ([ADR-0708](../../../docs/adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)).
//!
//! It needs no world, so a job has it too.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_datapack::Packs;
use wasmtime::component::LinkerInstance;

use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_vanilla::part;
use crate::plugin::host::val::{self, result_val, to_value};

/// The longest file that is read.
const MAX_FILE: u64 = 16 << 20;
/// The most bytes of files that the host keeps.
///
/// `ponytail:` nothing leaves the cache; a file that no longer fits is read from its pack
/// for each part. Upgrade path: drop the file that was read longest ago.
const CACHE: usize = 64 << 20;

/// The data packs of one instance, shared by all its plugins.
#[derive(Default)]
pub struct PackFiles {
    packs: Arc<Packs>,
    cache: Mutex<Cache>,
}

#[derive(Default)]
struct Cache {
    files: BTreeMap<(String, u32), Arc<[u8]>>,
    bytes: usize,
}

impl PackFiles {
    /// The files of `packs`.
    #[must_use]
    pub fn new(packs: Arc<Packs>) -> Arc<Self> {
        Arc::new(Self {
            packs,
            cache: Mutex::default(),
        })
    }

    /// The packs themselves.
    pub(crate) fn packs(&self) -> Arc<Packs> {
        Arc::clone(&self.packs)
    }

    fn read(&self, path: &str, copy: u32, offset: u64) -> Result<Vec<u8>, String> {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (path.to_owned(), copy);
        if let Some(bytes) = cache.files.get(&key) {
            return Ok(part(bytes, offset));
        }
        let found = usize::try_from(copy)
            .ok()
            .and_then(|copy| self.packs.read_copy(path, copy, MAX_FILE));
        let bytes: Arc<[u8]> = found
            .ok_or_else(|| format!("no data pack gives copy {copy} of `{path}`"))?
            .map_err(|e| format!("`{path}`: {e}"))?
            .into();
        let answer = part(&bytes, offset);
        if cache.bytes.saturating_add(bytes.len()) <= CACHE {
            cache.bytes += bytes.len();
            cache.files.insert(key, bytes);
        }
        Ok(answer)
    }

    fn call(&self, function: &str, args: &[Value]) -> Result<Value, ContractError> {
        match (function, args) {
            ("list", [Value::Str(folder)]) => Ok(Value::Str(self.packs.list(folder).join("\n"))),
            ("count", [Value::Str(path)]) => {
                let copies = self.packs.copies(path);
                Ok(Value::U32(u32::try_from(copies).unwrap_or(u32::MAX)))
            }
            ("read", [Value::Str(path), Value::U32(copy), Value::U64(offset)]) => self
                .read(path, *copy, *offset)
                .map(Value::Bytes)
                .map_err(failed),
            _ => Err(bad(function)),
        }
    }
}

/// Defines `function` for one plugin. It only reads, so a decide handler may call it.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    files: &Arc<PackFiles>,
) -> wasmtime::Result<()> {
    let (files, name) = (Arc::clone(files), function.to_owned());
    // Static types, as for the vanilla data ([ADR-0313](../../../docs/adr/ADR-0313-calls-have-static-types.md)).
    if function == "read" {
        return def.func_wrap(
            function,
            move |_, (path, copy, offset): (String, u32, u64)| {
                let answered = files.read(&path, copy, offset);
                Ok((answered.map_err(|why| failed(why).to_string()),))
            },
        );
    }
    def.func_new(function, move |_, _, params, results| {
        let answered = params
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(ContractError::BadCall)
            .and_then(|args| files.call(&name, &args));
        val::answer(results, result_val(answered));
        Ok(())
    })
}
