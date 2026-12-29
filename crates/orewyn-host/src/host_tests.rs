//! The host contract `host:tests/run`
//! ([ADR-0822](../../../docs/adr/ADR-0822-plugins-run-the-tests-of-data-packs.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_worlds::done;

/// The longest ID of a test.
const MAX_ID: usize = 1024;

/// The farthest block of the world border.
const MAX_ACROSS: u32 = 30_000_000;
/// The farthest y that a world can have.
const MAX_HEIGHT: u32 = 2048;

/// Three little-endian `s32`, near enough that the box of a structure there has positions.
fn position(bytes: &[u8]) -> Result<[i32; 3], ContractError> {
    let (all, []) = bytes.as_chunks::<4>() else {
        return Err(failed("a position is 12 bytes"));
    };
    let [x, y, z] = <[[u8; 4]; 3]>::try_from(all)
        .map_err(|_| failed("a position is 12 bytes"))?
        .map(i32::from_le_bytes);
    let across = x.unsigned_abs().max(z.unsigned_abs());
    if across > MAX_ACROSS || y.unsigned_abs() > MAX_HEIGHT {
        return Err(failed("the position is outside the world"));
    }
    Ok([x, y, z])
}

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        (
            "run",
            [
                Value::Handle(w),
                Value::Bytes(at),
                Value::Str(test),
                Value::U32(tag),
            ],
        ) => {
            if test.len() > MAX_ID {
                return Err(failed("a test ID is at most 1024 bytes"));
            }
            done(worlds.run_test(by, *w, position(at)?, test.clone(), *tag))
        }
        (f @ ("reset" | "clear"), [Value::Handle(w), Value::Bytes(at)]) => {
            done(worlds.change_test(by, *w, position(at)?, f == "clear"))
        }
        ("check", [Value::Handle(w), Value::Bytes(at), Value::Str(test)]) => {
            if test.len() > MAX_ID {
                return Err(failed("a test ID is at most 1024 bytes"));
            }
            done(worlds.check_test(*w, position(at)?, test))
        }
        ("in-environment", []) => Ok(Value::Bool(worlds.in_test_environment())),
        ("stop", []) => done(worlds.stop_all_tests(by)),
        _ => Err(bad(function)),
    }
}
