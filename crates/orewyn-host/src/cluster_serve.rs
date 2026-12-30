//! The providing end of a cluster call, on the service instance
//! ([ADR-0455](../../../../docs/adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).

use orewyn_shared::world::cluster::{ClusterAnswer, ClusterError, Plain, decode_args};

use crate::plugin::contracts::{ContractError, Registry, Value};
use crate::plugin::host::host_cluster::MAX_CALL_BYTES;

/// The most bytes of the error text of a call or a job: it is logged and recorded.
const MAX_ERROR_BYTES: usize = 4096;

/// Runs a call of a game instance on the provider in `registry`, waiting for it
/// when it is busy. Only for a caller that is in no plugin call.
///
/// # Errors
///
/// No provider answers, or it refuses or fails the call.
pub fn serve(registry: &Registry, contract: &str, function: &str, args: &[u8]) -> ClusterAnswer {
    let refused = |why: String| ClusterError::Refused(why);
    // The contracts of the platform, such as the storage, are never a plugin's to call.
    let provider = (!contract.starts_with("orewyn:") && !contract.starts_with("host:"))
        .then(|| registry.dynamic(contract))
        .flatten()
        .ok_or_else(|| {
            refused(format!(
                "no plugin of the service instance provides {contract}"
            ))
        })?;
    let args = decode_args(args)
        .ok_or_else(|| refused("the arguments are not plain values".to_owned()))?;
    let values = args.into_iter().map(value).collect();
    let result = provider
        .call_waiting(function, values)
        .map_err(|e| match e {
            ContractError::BadCall(why) => refused(why),
            ContractError::Failed(why) => ClusterError::Failed(capped(why)),
            other => ClusterError::Failed(capped(other.to_string())),
        })?;
    let result = plain(result)
        .ok_or_else(|| refused("the function returns a handle, which cannot cross".to_owned()))?;
    let size = match &result {
        Plain::Str(s) => s.len(),
        Plain::Bytes(b) => b.len(),
        _ => 0,
    };
    if size > MAX_CALL_BYTES {
        return Err(ClusterError::Failed(format!(
            "the answer of a cluster call is at most {MAX_CALL_BYTES} bytes"
        )));
    }
    Ok(result)
}

/// The text of an error, cut so that the answer fits.
pub(super) fn capped(mut why: String) -> String {
    why.truncate(why.floor_char_boundary(MAX_ERROR_BYTES));
    why
}

fn value(plain: Plain) -> Value {
    match plain {
        Plain::Unit => Value::Unit,
        Plain::Bool(b) => Value::Bool(b),
        Plain::U8(n) => Value::U8(n),
        Plain::U16(n) => Value::U16(n),
        Plain::U32(n) => Value::U32(n),
        Plain::U64(n) => Value::U64(n),
        Plain::S32(n) => Value::S32(n),
        Plain::S64(n) => Value::S64(n),
        Plain::Str(s) => Value::Str(s),
        Plain::Bytes(b) => Value::Bytes(b),
    }
}

fn plain(value: Value) -> Option<Plain> {
    Some(match value {
        Value::Unit => Plain::Unit,
        Value::Bool(b) => Plain::Bool(b),
        Value::U8(n) => Plain::U8(n),
        Value::U16(n) => Plain::U16(n),
        Value::U32(n) => Plain::U32(n),
        Value::U64(n) => Plain::U64(n),
        Value::S32(n) => Plain::S32(n),
        Value::S64(n) => Plain::S64(n),
        Value::Str(s) => Plain::Str(s),
        Value::Bytes(b) => Plain::Bytes(b),
        Value::Handle(_) => return None,
    })
}
