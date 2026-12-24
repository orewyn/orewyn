//! The host contract `host:storage/write`: save a world, write its stored chunks, export it.

use crate::plugin::contracts::{ContractError, Value};
use crate::kernel::{ExportFormat, ExportRequest, Region, Sender, Worlds};

use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_blocks::{blocks, ints};

/// The box of an export from its bytes: two corners, or nothing for the whole world.
fn region(bytes: &[u8]) -> Result<Option<Region>, ContractError> {
    if bytes.is_empty() {
        return Ok(None);
    }
    match ints::<3>(bytes)?.as_slice() {
        [a, b] => Ok(Some(Region::new(*a, *b))),
        _ => Err(failed("a region is two corners, 24 bytes")),
    }
}

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let done = |r: Result<(), String>| r.map(|()| Value::Unit).map_err(failed);
    match (function, args) {
        ("save-world", [Value::Handle(w)]) => done(worlds.save_world(by, *w)),
        ("set-stored-blocks", [Value::Handle(w), Value::Bytes(b), Value::Bool(updates)]) => {
            done(worlds.set_stored_blocks(by, *w, blocks(b)?, *updates))
        }
        (
            "export-world",
            [
                Value::Handle(w),
                Value::Str(format),
                Value::Str(path),
                Value::Bytes(at),
            ],
        ) => {
            let format = ExportFormat::parse(format).ok_or_else(|| {
                failed(format!(
                    "no format `{format}`; use anvil, polar, slime or schem"
                ))
            })?;
            let request = ExportRequest {
                format,
                path: path.clone(),
                region: region(at)?,
            };
            done(worlds.export(by, *w, request))
        }
        ("export-status", [Value::Str(path)]) => worlds
            .export_status(by, path)
            .map(Value::Bool)
            .map_err(failed),
        (f, _) => Err(bad(f)),
    }
}
