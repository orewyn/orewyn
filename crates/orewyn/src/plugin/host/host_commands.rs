//! `host:commands/run`: a plugin asks to run a command line.

use uuid::Uuid;

use crate::kernel::events::wire::Heard;
use crate::kernel::{Asked, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

/// The most bytes of a line.
const MAX_LINE: usize = 32 * 1024;

/// A UUID as text; empty means none.
pub(super) fn uuid(text: &str) -> Result<Option<Uuid>, ContractError> {
    if text.is_empty() {
        return Ok(None);
    }
    Uuid::try_parse(text)
        .map(Some)
        .map_err(|_| failed(format!("not a UUID: {text}")))
}

/// `x`, `y`, `z`, yaw and pitch, five finite little-endian `f64`.
fn place(bytes: &[u8]) -> Option<([f64; 3], [f32; 2])> {
    let (all, []) = bytes.as_chunks::<8>() else {
        return None;
    };
    let [x, y, z, yaw, pitch] = <[[u8; 8]; 5]>::try_from(all).ok()?.map(f64::from_le_bytes);
    let finite = [x, y, z, yaw, pitch].iter().all(|v| v.is_finite());
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java keeps angles as floats"
    )]
    finite.then_some(([x, y, z], [yaw as f32, pitch as f32]))
}

/// How much of a command is heard: 0 all, 1 no failures, and else nothing.
pub(super) fn heard_of(heard: u8) -> Heard {
    match heard {
        0 => Heard::All,
        1 => Heard::NoFailures,
        _ => Heard::Nothing,
    }
}

/// Answers `host:commands/run`.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let (
        "run",
        [
            Value::Str(line),
            Value::Str(sender),
            Value::Str(executor),
            Value::Str(world),
            Value::Bytes(at),
            Value::U8(level),
            Value::U8(heard),
            Value::U32(console),
            Value::U32(tag),
        ],
    ) = (function, args)
    else {
        return Err(bad(function));
    };
    if line.len() > MAX_LINE {
        return Err(failed("a command line is at most 32 KiB"));
    }
    let (position, rotation) = place(at).ok_or_else(|| bad(function))?;
    let heard = heard_of(*heard);
    let ask = Asked {
        plugin: by.plugin.to_owned(),
        line: line.clone(),
        sender: uuid(sender)?,
        executor: uuid(executor)?,
        world: world.clone(),
        position,
        rotation,
        level: *level,
        heard,
        console: *console,
        tag: *tag,
    };
    worlds
        .run_command(by, ask)
        .map(|()| Value::Unit)
        .map_err(failed)
}
