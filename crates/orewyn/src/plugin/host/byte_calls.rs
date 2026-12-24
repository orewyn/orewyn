//! Contract calls that carry bytes, with static types.
//!
//! A `list<u8>` in a call with dynamic values is one [`Val`](wasmtime::component::Val) for each
//! byte: a chunk of 20 KB becomes most of a megabyte, built and dropped a byte at a time. With
//! static types Wasmtime copies the bytes in one go. The shapes here are those of the engine
//! contracts and the region hooks; a call with another shape goes the dynamic way, with the same
//! result ([ADR 0161](../../docs/adr/0161-contract-calls-with-bytes-are-typed.md)).

use crate::plugin::contracts::{ContractError, Handle, Value};
use wasmtime::Store;
use wasmtime::component::{ComponentNamedList, Func, Lift, Lower};

use crate::plugin::host::bindings::host::types::handles::WorldHandle;
use crate::plugin::host::ctx::Ctx;

type Answer = Result<Value, ContractError>;

const fn handle(h: Handle) -> WorldHandle {
    WorldHandle {
        slot: h.slot,
        generation: h.generation,
    }
}

/// Calls `func` with static types when the arguments have a known shape that carries bytes.
/// `None`: the function was not called.
pub(crate) fn call(func: Func, store: &mut Store<Ctx>, args: &[Value]) -> Option<Answer> {
    match args {
        // orewyn:world-gen/api.generate
        [
            Value::Handle(w),
            Value::S64(seed),
            Value::Bytes(chunk),
            Value::U8(status),
            Value::Bytes(near),
        ] => bytes_or_unit(
            func,
            store,
            (
                handle(*w),
                *seed,
                chunk.as_slice(),
                *status,
                near.as_slice(),
            ),
        ),
        // orewyn:lighting/api.light
        [Value::Handle(w), Value::Bytes(a), Value::Bytes(b)] => {
            bytes_or_unit(func, store, (handle(*w), a.as_slice(), b.as_slice()))
        }
        // orewyn:world-storage/api.load and .save
        [Value::Handle(w), Value::Bytes(a)] => {
            bytes_or_unit(func, store, (handle(*w), a.as_slice()))
        }
        // The merge and split hooks.
        [Value::U64(key), Value::Bytes(a)] => bytes_or_unit(func, store, (*key, a.as_slice())),
        // orewyn:world-upgrade/api.upgrade
        [Value::Str(kind), Value::S32(version), Value::Bytes(nbt)] => {
            bytes_or_unit(func, store, (kind.as_str(), *version, nbt.as_slice()))
        }
        _ => None,
    }
}

/// Calls a function that returns `result<list<u8>, string>` or `result<_, string>`.
fn bytes_or_unit<P>(func: Func, store: &mut Store<Ctx>, params: P) -> Option<Answer>
where
    P: ComponentNamedList + Lower + Copy + Send + Sync,
{
    typed::<P, Vec<u8>>(func, store, params, Value::Bytes)
        .or_else(|| typed::<P, ()>(func, store, params, |()| Value::Unit))
}

fn typed<P, R>(
    func: Func,
    store: &mut Store<Ctx>,
    params: P,
    value: impl FnOnce(R) -> Value,
) -> Option<Answer>
where
    P: ComponentNamedList + Lower + Send + Sync,
    R: Lift + Send + Sync + 'static,
{
    let func = func.typed::<P, (Result<R, String>,)>(&*store).ok()?;
    Some(match func.call(store, params) {
        Ok((Ok(r),)) => Ok(value(r)),
        Ok((Err(e),)) => Err(ContractError::Failed(e)),
        Err(e) => Err(ContractError::Trapped(format!("{e:#}"))),
    })
}
