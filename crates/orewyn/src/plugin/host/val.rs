//! Wasmtime component values and contract values.

use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::ctx::Ctx;
use wasmtime::component::types::ComponentFunc;
use wasmtime::component::{LinkerInstance, Type, Val};
use wasmtime::{AsContextMut, StoreContextMut};

/// A contract argument from a component value.
pub fn to_value(v: &Val) -> Result<Value, String> {
    Ok(match v {
        Val::Bool(b) => Value::Bool(*b),
        Val::U8(n) => Value::U8(*n),
        Val::U16(n) => Value::U16(*n),
        Val::U32(n) => Value::U32(*n),
        Val::U64(n) => Value::U64(*n),
        Val::S32(n) => Value::S32(*n),
        Val::S64(n) => Value::S64(*n),
        Val::String(s) => Value::Str(s.clone()),
        Val::List(items) => Value::Bytes(
            items
                .iter()
                .map(|i| match i {
                    Val::U8(b) => Ok(*b),
                    other => Err(format!("a list of {other:?}")),
                })
                .collect::<Result<_, _>>()?,
        ),
        Val::Record(fields) => Value::Handle(handle_of(fields)?),
        other => return Err(format!("the value {other:?} cannot cross a contract")),
    })
}

/// The arguments of a call with dynamic values.
pub(crate) fn values(params: &[Val]) -> Result<Vec<Value>, ContractError> {
    params
        .iter()
        .map(to_value)
        .collect::<Result<_, _>>()
        .map_err(ContractError::BadCall)
}

/// Defines `function` with dynamic values: `ask` gets its arguments.
pub(crate) fn link_dynamic(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    ask: impl Fn(StoreContextMut<'_, Ctx>, &[Value]) -> Result<Value, ContractError>
    + Send
    + Sync
    + 'static,
) -> wasmtime::Result<()> {
    def.func_new(function, move |mut cx, _, params, results| {
        let answered = values(params).and_then(|args| ask(cx.as_context_mut(), &args));
        answer(results, result_val(answered));
        Ok(())
    })
}

fn handle_of(fields: &[(String, Val)]) -> Result<Handle, String> {
    let get = |name: &str| {
        fields.iter().find_map(|(n, v)| match v {
            Val::U32(x) if n == name => Some(*x),
            _ => None,
        })
    };
    match (get("slot"), get("generation")) {
        (Some(slot), Some(generation)) => Ok(Handle { slot, generation }),
        _ => Err("a record that is not a handle".to_owned()),
    }
}

/// Refuses arguments that are not the types of the function: Wasmtime would fail
/// the call, which counts as a trap of the provider.
///
/// # Errors
///
/// [`ContractError::BadCall`] with what does not fit.
pub(crate) fn fits(function: &ComponentFunc, args: &[Value]) -> Result<(), ContractError> {
    let params: Vec<Type> = function.params().map(|(_, ty)| ty).collect();
    let fit = params.len() == args.len()
        && params.iter().zip(args).all(|pair| match pair {
            (Type::Bool, Value::Bool(_))
            | (Type::U8, Value::U8(_))
            | (Type::U16, Value::U16(_))
            | (Type::U32, Value::U32(_))
            | (Type::U64, Value::U64(_))
            | (Type::S32, Value::S32(_))
            | (Type::S64, Value::S64(_))
            | (Type::String, Value::Str(_))
            // A handle is the one record that crosses a contract.
            | (Type::Record(_), Value::Handle(_)) => true,
            (Type::List(list), Value::Bytes(_)) => matches!(list.ty(), Type::U8),
            _ => false,
        });
    if fit {
        return Ok(());
    }
    let handle = params.iter().any(|p| matches!(p, Type::Record(_)));
    Err(ContractError::BadCall(if handle {
        "the function takes a handle, or other arguments than these".to_owned()
    } else {
        "the function takes other arguments than these".to_owned()
    }))
}

/// A component value from a contract value.
pub fn to_val(v: &Value) -> Val {
    match v {
        Value::Unit => Val::Tuple(Vec::new()),
        Value::Bool(b) => Val::Bool(*b),
        Value::U8(n) => Val::U8(*n),
        Value::U16(n) => Val::U16(*n),
        Value::U32(n) => Val::U32(*n),
        Value::U64(n) => Val::U64(*n),
        Value::S32(n) => Val::S32(*n),
        Value::S64(n) => Val::S64(*n),
        Value::Str(s) => Val::String(s.clone()),
        Value::Bytes(b) => Val::List(b.iter().map(|x| Val::U8(*x)).collect()),
        Value::Handle(h) => Val::Record(vec![
            ("slot".to_owned(), Val::U32(h.slot)),
            ("generation".to_owned(), Val::U32(h.generation)),
        ]),
    }
}

/// Writes the one result of a host function. The plugin chooses the signature of its
/// import, so the slice is never indexed: [`linker`](crate::plugin::host) refuses an
/// import with no result, and a function that gets none anyway writes nothing.
pub fn answer(results: &mut [Val], value: Val) {
    if let Some(result) = results.first_mut() {
        *result = value;
    }
}

/// The `result<T, string>` that a contract function returns.
pub fn result_val(r: Result<Value, ContractError>) -> Val {
    match r {
        Ok(Value::Unit) => Val::Result(Ok(None)),
        Ok(v) => Val::Result(Ok(Some(Box::new(to_val(&v))))),
        Err(e) => Val::Result(Err(Some(Box::new(Val::String(e.to_string()))))),
    }
}

/// A contract result from the `result<T, string>` a provider returned.
pub fn from_result_val(v: &Val) -> Result<Value, ContractError> {
    match v {
        Val::Result(Ok(None)) => Ok(Value::Unit),
        Val::Result(Ok(Some(inner))) => to_value(inner).map_err(ContractError::BadCall),
        Val::Result(Err(Some(e))) => match &**e {
            Val::String(s) => Err(ContractError::Failed(s.clone())),
            other => Err(ContractError::BadCall(format!("error {other:?}"))),
        },
        other => Err(ContractError::BadCall(format!(
            "the provider returned {other:?}"
        ))),
    }
}
