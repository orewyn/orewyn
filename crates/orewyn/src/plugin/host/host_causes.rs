//! Answers the calls of `host:blocks/write` that cause something in a world, and the
//! claims of points of interest.

use crate::kernel::{Deed, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};

use super::host_api::failed;

pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    world: Handle,
    args: &[Value],
) -> Result<Value, ContractError> {
    if matches!(function, "claim-point" | "release-point") {
        return super::host_blocks::points::hold(worlds, by, function, world, args);
    }
    let deed = match (function, args) {
        ("break-naturally", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            Deed::Break([*x, *y, *z])
        }
        ("bone-meal", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            Deed::BoneMeal([*x, *y, *z])
        }
        ("grow-tree", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            Deed::GrowTree([*x, *y, *z])
        }
        (
            "level-event",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::S32(event),
                Value::S32(data),
            ],
        ) => Deed::LevelEvent {
            pos: [*x, *y, *z],
            event: *event,
            data: *data,
        },
        _ => {
            return Err(failed(format!(
                "no function `{function}` takes these arguments"
            )));
        }
    };
    worlds
        .cause(by, world, deed)
        .map(|()| Value::Unit)
        .map_err(failed)
}
