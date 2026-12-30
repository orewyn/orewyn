//! The host contract `host:cache/shared`: the values that the copies of one plugin share.
//!
//! It needs no world, so a job has it too. The values change nothing that anyone sees, so a
//! decide handler may use it.

use orewyn_model::clock::{Clock as _, SystemClock};
use wasmtime::StoreContextMut;
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::shared_cache::MAX_KEY;

/// `Ok` when the key is short enough, or else what the plugin reads.
fn checked(key: &[u8]) -> Result<(), String> {
    if key.len() > MAX_KEY {
        return Err(failed(format!("a cache key is at most {MAX_KEY} bytes")).to_string());
    }
    Ok(())
}

fn get(cx: &Ctx, key: &[u8]) -> Result<Option<Vec<u8>>, String> {
    checked(key)?;
    Ok(cx.shared.cache.get(key).map(|value| value.to_vec()))
}

/// Defines `function` for one plugin. Its types are static: as dynamic values each byte of a
/// value would be one `Val`
/// ([ADR-0313](../../../docs/adr/ADR-0313-calls-have-static-types.md)).
pub(crate) fn link(def: &mut LinkerInstance<'_, Ctx>, function: &str) -> wasmtime::Result<()> {
    match function {
        "get" => def.func_wrap(
            function,
            |cx: StoreContextMut<'_, Ctx>, (key,): (Vec<u8>,)| Ok((get(cx.data(), &key),)),
        ),
        "claim" => def.func_wrap(
            function,
            |cx: StoreContextMut<'_, Ctx>, (key,): (Vec<u8>,)| {
                let data = cx.data();
                Ok((checked(&key).map(|()| data.shared.cache.claim(data.holder, &key)),))
            },
        ),
        "wait" => def.func_wrap(
            function,
            |cx: StoreContextMut<'_, Ctx>, (key,): (Vec<u8>,)| {
                let data = cx.data();
                // Half of what is left of the call, so that it can still compute the value.
                let limit = data.shared.limits.hard_deadline;
                let limit = limit.saturating_sub(SystemClock.since(data.started)) / 2;
                let waited = checked(&key).map(|()| {
                    let value = data.shared.cache.wait(data.holder, &key, limit);
                    value.map(|value| value.to_vec())
                });
                Ok((waited,))
            },
        ),
        "put" => def.func_wrap(
            function,
            |cx: StoreContextMut<'_, Ctx>, (key, value): (Vec<u8>, Vec<u8>)| {
                let kept = checked(&key).map(|()| cx.data().shared.cache.put(&key, value));
                Ok((kept,))
            },
        ),
        _ => Err(wasmtime::Error::msg(bad(function).to_string())),
    }
}
