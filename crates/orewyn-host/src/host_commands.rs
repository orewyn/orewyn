//! `host:commands/run`: a plugin asks to run a command line.

use crate::plugin::host::host_worlds::done;
use uuid::Uuid;

use crate::kernel::events::wire::Heard;
use crate::kernel::{AskKind, Asked, Sender, Worlds};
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

/// `x`, `y`, `z`, yaw and pitch, five finite little-endian `f64`, then the anchor: 0 for
/// the feet, 1 for the eyes.
fn place(bytes: &[u8]) -> Option<([f64; 3], [f32; 2], bool)> {
    let (&anchor, numbers) = bytes.split_last()?;
    let (all, []) = numbers.as_chunks::<8>() else {
        return None;
    };
    let [x, y, z, yaw, pitch] = <[[u8; 8]; 5]>::try_from(all).ok()?.map(f64::from_le_bytes);
    let finite = [x, y, z, yaw, pitch].iter().all(|v| v.is_finite());
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java keeps angles as floats"
    )]
    (finite && anchor <= 1).then_some(([x, y, z], [yaw as f32, pitch as f32], anchor == 1))
}

/// How much of a command is heard: 0 all, 1 no failures, and else nothing.
pub(super) fn heard_of(heard: u8) -> Heard {
    match heard {
        0 => Heard::All,
        1 => Heard::NoFailures,
        _ => Heard::Nothing,
    }
}

/// A line or words to resolve, and the source that they are for.
fn asked(
    by: &Sender<'_>,
    [line, sender, executor, world]: [&String; 4],
    at: &[u8],
    [origin, console, tag]: [u32; 3],
    level: u8,
) -> Result<Asked, ContractError> {
    if line.len() > MAX_LINE {
        return Err(failed("a command line is at most 32 KiB"));
    }
    let (position, rotation, eyes) = place(at).ok_or_else(|| bad("run"))?;
    Ok(Asked {
        plugin: by.plugin.to_owned(),
        line: line.clone(),
        sender: uuid(sender)?,
        executor: uuid(executor)?,
        world: world.clone(),
        position,
        rotation,
        eyes,
        level,
        origin,
        heard: Heard::All,
        console,
        tag,
        kind: AskKind::Line,
    })
}

/// What `function`, `return-run` and `return-value` ask.
fn function_or_return(
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Asked, ContractError> {
    Ok(match (function, args) {
        (
            "function",
            [
                Value::Str(name),
                Value::Str(arguments),
                Value::Str(sender),
                Value::Str(executor),
                Value::Str(world),
                Value::Bytes(at),
                Value::U8(level),
                Value::U32(origin),
                Value::U8(heard),
                Value::U32(console),
                Value::U32(tag),
            ],
        ) => {
            if name.contains(' ') {
                return Err(failed("a function ID has no space"));
            }
            let line = format!("{name} {arguments}");
            Asked {
                heard: heard_of(*heard),
                kind: AskKind::Function,
                ..asked(
                    by,
                    [&line, sender, executor, world],
                    at,
                    [*origin, *console, *tag],
                    *level,
                )?
            }
        }
        (
            "return-run",
            [
                Value::Str(line),
                Value::Str(sender),
                Value::Str(executor),
                Value::Str(world),
                Value::Bytes(at),
                Value::U8(level),
                Value::U32(origin),
                Value::U8(heard),
                Value::U32(console),
            ],
        ) => Asked {
            heard: heard_of(*heard),
            kind: AskKind::ReturnRun,
            ..asked(
                by,
                [line, sender, executor, world],
                at,
                [*origin, *console, 0],
                *level,
            )?
        },
        ("return-value", [Value::S32(value)]) => {
            let none = String::new();
            Asked {
                kind: AskKind::Return(*value),
                ..asked(by, [&none, &none, &none, &none], &[0; 41], [0, 0, 0], 0)?
            }
        }
        _ => return Err(bad(function)),
    })
}

/// Answers `host:commands/run`.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ask = match (function, args) {
        (
            "run",
            [
                Value::Str(line),
                Value::Str(sender),
                Value::Str(executor),
                Value::Str(world),
                Value::Bytes(at),
                Value::U8(level),
                Value::U32(origin),
                Value::U8(heard),
                Value::U32(console),
                Value::U32(tag),
            ],
        ) => Asked {
            heard: heard_of(*heard),
            ..asked(
                by,
                [line, sender, executor, world],
                at,
                [*origin, *console, *tag],
                *level,
            )?
        },
        (
            "resolve",
            [
                Value::Str(text),
                Value::Str(sender),
                Value::Str(executor),
                Value::Str(world),
                Value::Bytes(at),
                Value::U8(level),
                Value::U32(origin),
                Value::U32(console),
                Value::U32(tag),
            ],
        ) => Asked {
            kind: AskKind::Resolve,
            ..asked(
                by,
                [text, sender, executor, world],
                at,
                [*origin, *console, *tag],
                *level,
            )?
        },
        (
            "list",
            [
                Value::Str(sender),
                Value::U8(level),
                Value::U32(origin),
                Value::U32(console),
                Value::U32(tag),
            ],
        ) => {
            let none = String::new();
            Asked {
                kind: AskKind::List,
                ..asked(
                    by,
                    [&none, sender, &none, &none],
                    &[0; 41],
                    [*origin, *console, *tag],
                    *level,
                )?
            }
        }
        _ => function_or_return(by, function, args)?,
    };
    done(worlds.run_command(by, ask))
}
