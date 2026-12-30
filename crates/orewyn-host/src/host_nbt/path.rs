//! `host:nbt/path`: NBT paths on a value that the plugin holds.

use crate::model::{Applied, DataAction, MAX_DATA_BYTES, Refusal, shown};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

use super::{parsed, sized};

/// The most bytes of a value that is shown: its text is many times its size.
const LONGEST_SHOWN: usize = 256 * 1024;

/// Answers one call of `host:nbt/path`.
pub(crate) fn call(function: &str, args: &[Value]) -> Result<Value, ContractError> {
    if let ("show", [Value::Bytes(value)]) = (function, args) {
        if value.len() > LONGEST_SHOWN {
            return Err(failed(format!(
                "a value that is shown is at most {LONGEST_SHOWN} bytes"
            )));
        }
        return shown(value).map(Value::Bytes).map_err(failed);
    }
    let [Value::Bytes(data), Value::Str(path), rest @ ..] = args else {
        return Err(bad(function));
    };
    if data.len() > MAX_DATA_BYTES {
        return Err(failed(format!("data holds at most {MAX_DATA_BYTES} bytes")));
    }
    let path = parsed(path)?;
    let action = match (function, rest) {
        ("select", []) => DataAction::Get,
        ("remove", []) => DataAction::Remove,
        ("merge", [Value::Bytes(with)]) => DataAction::merge(sized(with)?).map_err(failed)?,
        ("set", [Value::Bytes(to)]) => DataAction::set(sized(to)?).map_err(failed)?,
        ("insert", [Value::S32(index), Value::Bytes(element)]) => {
            DataAction::insert(*index, sized(element)?).map_err(failed)?
        }
        _ => return Err(bad(function)),
    };
    let answer = match action.apply(&path, data, &[]) {
        Ok(Applied::Answer(answer)) => answer,
        Ok(Applied::Unchanged) => changed(0, &[]),
        Ok(Applied::Changed(new, count)) => changed(count, &new),
        Err(Refusal::Path(why)) => [&[why.code()], why.to_string().as_bytes()].concat(),
        Err(why) => return Err(failed(why.to_string())),
    };
    Ok(Value::Bytes(answer))
}

/// The answer of a change.
fn changed(count: usize, new: &[u8]) -> Vec<u8> {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    [&[0], &count.to_le_bytes()[..], new].concat()
}
