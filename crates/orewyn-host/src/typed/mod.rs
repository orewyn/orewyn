//! Calls with static types, for the signatures that contracts use most.
//!
//! With dynamic values every argument and result is a [`Val`](wasmtime::component::Val): a
//! `list<u8>` is one for each byte, and a handle is a list of two named fields. With static types
//! Wasmtime copies the values straight in and out, so a call allocates nothing for them. A
//! signature that the table below does not name goes the dynamic way, with the same result
//! ([ADR-0313](../../../../docs/adr/ADR-0313-calls-have-static-types.md)).

#[cfg(test)]
mod tests;
mod values;

use crate::plugin::contracts::{ContractError, Value};
use wasmtime::component::types::ComponentFunc;
use wasmtime::component::{Func, LinkerInstance, Type};
use wasmtime::{Store, StoreContextMut};

use crate::plugin::host::ctx::Ctx;
use values::{Byte, Bytes, Flag, Id, Int, Nothing, Params, Reply, Str, Uint, Ulong};

type Answer = Result<Value, ContractError>;

/// Calls an export with static types. `None`: the arguments are not those of the signature, and
/// the function was not called.
pub(crate) type Invoke = fn(Func, &mut Store<Ctx>, &[Value]) -> Option<Answer>;

/// What to do with the signature that a function has.
trait Visit {
    type Out;
    fn visit<P: Params, R: Reply>(self) -> Self::Out;
}

/// Hands the static types of a function's signature to `visit`. `None`: no static types for it.
fn signature<V: Visit>(function: &ComponentFunc, visit: V) -> Option<V::Out> {
    let params: Vec<Type> = function.params().map(|(_, ty)| ty).collect();
    let mut results = function.results();
    let (Some(Type::Result(result)), None) = (results.next(), results.next()) else {
        return None;
    };
    if !matches!(result.err(), Some(Type::String)) {
        return None;
    }
    let ok = result.ok();
    macro_rules! reply {
        ($params:ty, $($reply:ty),*) => {
            $(if <$reply as Reply>::fits(ok.as_ref()) {
                return Some(visit.visit::<$params, $reply>());
            })*
        };
    }
    macro_rules! table {
        ($($params:ty),* $(,)?) => {
            $(if <$params as Params>::fits(&params) {
                reply!($params, Nothing, Str, Uint, Bytes, Flag, Ulong, Id);
                return None;
            })*
        };
    }
    table!(
        (),
        (Id,),
        (Str,),
        (Uint,),
        (Bytes,),
        (Id, Str),
        (Id, Bytes),
        (Id, Uint),
        (Id, Id),
        (Str, Str),
        (Ulong, Bytes),
        (Id, Str, Str),
        (Id, Str, Uint),
        (Id, Uint, Str),
        (Id, Uint, Id),
        (Id, Byte, Bytes),
        (Id, Bytes, Flag),
        (Id, Int, Int, Int),
        // host:blocks/read.section
        (Id, Int, Int, Int, Ulong),
        // host:telemetry/write
        (Byte, Str, Bytes),
        (Str, Bytes),
        (Uint, Str, Bytes),
        // orewyn:world-gen/api.generate
        (Id, Bytes, Bytes, Byte, Bytes),
    );
    None
}

/// The typed call of an export, if its signature has one.
pub(crate) fn invoker(function: &ComponentFunc) -> Option<Invoke> {
    struct Export;
    impl Visit for Export {
        type Out = Invoke;
        fn visit<P: Params, R: Reply>(self) -> Invoke {
            invoke::<P, R>
        }
    }
    signature(function, Export)
}

fn invoke<P: Params, R: Reply>(
    func: Func,
    store: &mut Store<Ctx>,
    args: &[Value],
) -> Option<Answer> {
    let params = P::borrow(args)?;
    let func = func
        .typed::<P::Borrowed<'_>, (Result<R::Ok, String>,)>(&*store)
        .ok()?;
    Some(match func.call(store, params) {
        Ok((Ok(ok),)) => Ok(R::value(ok)),
        Ok((Err(e),)) => Err(ContractError::Failed(e)),
        Err(e) => Err(ContractError::Trapped(format!("{e:#}"))),
    })
}

/// Defines an import with static types that `answer` answers. `None`: its signature has no
/// static types.
pub(crate) fn link<F>(
    def: &mut LinkerInstance<'_, Ctx>,
    name: &str,
    function: &ComponentFunc,
    answer: F,
) -> Option<wasmtime::Result<()>>
where
    F: Fn(StoreContextMut<'_, Ctx>, &[Value]) -> Answer + Send + Sync + 'static,
{
    struct Import<'a, 'l, F> {
        def: &'a mut LinkerInstance<'l, Ctx>,
        name: &'a str,
        answer: F,
    }
    impl<F> Visit for Import<'_, '_, F>
    where
        F: Fn(StoreContextMut<'_, Ctx>, &[Value]) -> Answer + Send + Sync + 'static,
    {
        type Out = wasmtime::Result<()>;
        fn visit<P: Params, R: Reply>(self) -> Self::Out {
            let answer = self.answer;
            self.def.func_wrap(self.name, move |cx, params: P::Owned| {
                let values = P::values(params);
                let reply = answer(cx, values.as_ref())
                    .map_err(|e| e.to_string())
                    .and_then(|v| {
                        R::ok(v).ok_or_else(|| "the answer is not of the function's type".into())
                    });
                Ok::<(Result<R::Ok, String>,), _>((reply,))
            })
        }
    }
    signature(function, Import { def, name, answer })
}
