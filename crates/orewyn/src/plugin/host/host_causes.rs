//! Answers the calls of `host:blocks/write` that cause something in a world.

use crate::kernel::{Deed, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};

use super::host_api::failed;
use super::host_worlds::parse_spawn;

pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    world: Handle,
    args: &[Value],
) -> Result<Value, ContractError> {
    let point = |text: &str| {
        let at = parse_spawn(text)?.ok_or_else(|| failed("a position is `x y z`"))?;
        Ok::<_, ContractError>([at.0, at.1, at.2])
    };
    let deed = match (function, args) {
        (
            "explode",
            [
                Value::Str(at),
                Value::U32(power),
                Value::Bool(fire),
                Value::Bool(breaks),
            ],
        ) => Deed::Explode {
            at: point(at)?,
            power: *power,
            fire: *fire,
            breaks: *breaks,
        },
        ("strike-lightning", [Value::Str(at), Value::Bool(harmless)]) => Deed::Lightning {
            at: point(at)?,
            harmless: *harmless,
        },
        ("break-naturally", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            Deed::Break([*x, *y, *z])
        }
        ("bone-meal", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            Deed::BoneMeal([*x, *y, *z])
        }
        ("grow-tree", [Value::S32(x), Value::S32(y), Value::S32(z)]) => {
            Deed::GrowTree([*x, *y, *z])
        }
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
