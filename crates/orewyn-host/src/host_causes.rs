//! Answers the calls of `host:blocks/write` that cause something in a world, and the
//! claims of points of interest.

use orewyn_shared::world::behaviour::Growing;

use crate::kernel::{Deed, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_worlds::done;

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
    if let ("bone-meal" | "grow-tree", [Value::S32(x), Value::S32(y), Value::S32(z)]) =
        (function, args)
    {
        let how = if function == "bone-meal" {
            Growing::BoneMeal
        } else {
            Growing::Tree
        };
        let ticket = worlds.grow(by, world, [*x, *y, *z], how);
        return ticket.map(Value::U64).map_err(failed);
    }
    if let ("visit", [Value::S32(x), Value::S32(y), Value::S32(z)]) = (function, args) {
        let deed = Deed::Visit {
            pos: [*x, *y, *z],
            plugin: by.plugin.to_owned(),
        };
        return done(worlds.cause(by, world, deed));
    }
    if let (
        "level-event-except",
        [
            Value::S32(x),
            Value::S32(y),
            Value::S32(z),
            Value::S32(event),
            Value::S32(data),
            Value::Handle(except),
        ],
    ) = (function, args)
    {
        let what = ([*x, *y, *z], *event, *data);
        return done(worlds.level_event_except(by, world, what, *except));
    }
    let deed = match (function, args) {
        ("break-naturally", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            Deed::Break([*x, *y, *z])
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
            except: None,
        },
        _ => {
            return Err(failed(format!(
                "no function `{function}` takes these arguments"
            )));
        }
    };
    done(worlds.cause(by, world, deed))
}
