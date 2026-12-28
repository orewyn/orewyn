//! The host contract `host:tests/run`
//! ([ADR-0782](../../../docs/adr/ADR-0782-plugins-run-the-tests-of-data-packs.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_worlds::done;

/// The longest ID of a test.
const MAX_ID: usize = 1024;

/// Three little-endian `s32`.
fn position(bytes: &[u8]) -> Result<[i32; 3], ContractError> {
    let (all, []) = bytes.as_chunks::<4>() else {
        return Err(failed("a position is 12 bytes"));
    };
    <[[u8; 4]; 3]>::try_from(all)
        .map(|p| p.map(i32::from_le_bytes))
        .map_err(|_| failed("a position is 12 bytes"))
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
        ("stop", []) => done(worlds.stop_all_tests(by)),
        _ => Err(bad(function)),
    }
}
