//! The host contract `host:clients`: a player's game mode and abilities,
//! kicks and teleports
//! ([ADR 0111](../../../docs/adr/0111-host-clients-and-the-setback-rule.md)).

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::{Abilities, GameMode, PlayerCommand, Text};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::is_identifier;

mod travel;

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

/// Answers one call of `host:clients/read` or `host:clients/manage`; the
/// player handle is the first argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let row = worlds.client(player).map_err(failed)?;
    let op = match (contract, function, rest) {
        ("host:clients/read", "game-mode", []) => return Ok(Value::Str(row.mode.name().into())),
        ("host:clients/read", "abilities", []) => return Ok(Value::Str(row.abilities.to_text())),
        ("host:clients/read", "client-info", []) => return Ok(Value::Str(row.info.to_text())),
        ("host:clients/read", "latency", []) => {
            let ms = row
                .latency
                .map_or(-1, |ms| i32::try_from(ms).unwrap_or(i32::MAX));
            return Ok(Value::S32(ms));
        }
        ("host:clients/read", "stance", []) => return Ok(Value::Str(row.stance.to_text())),
        ("host:clients/read", "riding", []) => {
            let ride = row.ride.as_ref().map(crate::model::Ride::to_text);
            return Ok(Value::Str(ride.unwrap_or_default()));
        }
        ("host:clients/read", "operator-level", []) => {
            return Ok(Value::U32(row.operator.into()));
        }
        ("host:clients/read", "has-permission", [Value::Str(name)]) => {
            return worlds
                .has_permission(player, name)
                .map(Value::Bool)
                .map_err(failed);
        }
        ("host:clients/manage", "kick", [Value::Str(reason)]) => {
            ClientOp::Kick(Text::plain(reason.clone()))
        }
        ("host:clients/manage", "teleport", [Value::Str(at)]) => teleport(at)?,
        ("host:clients/manage", "set-game-mode", [Value::Str(mode)]) => ClientOp::GameMode(
            GameMode::parse(mode).ok_or_else(|| failed(format!("no game mode `{mode}`")))?,
        ),
        ("host:clients/manage", "ping", [Value::S32(id)]) => {
            ClientOp::Show(PlayerCommand::Ping(*id))
        }
        ("host:clients/manage", "send-payload", [Value::Str(channel), Value::Bytes(data)]) => {
            payload(channel, data)?
        }
        ("host:clients/manage", "store-cookie", [Value::Str(key), Value::Bytes(data)]) => {
            travel::store_cookie(key, data)?
        }
        ("host:clients/manage", "transfer", [Value::Str(host), Value::U32(port)]) => {
            travel::transfer(host, *port)?
        }
        ("host:clients/manage", "send-to-instance", [Value::Str(instance)]) => {
            travel::switch(instance)?
        }
        ("host:clients/manage", "set-abilities", [Value::Str(text)]) => {
            ClientOp::Abilities(Abilities::from_text(text, row.abilities).map_err(failed)?)
        }
        (_, f, _) => {
            return Err(ContractError::BadCall(format!(
                "{f}: the arguments do not match the contract"
            )));
        }
    };
    worlds
        .client_op(by, player, op)
        .map(|()| Value::Unit)
        .map_err(failed)
}

/// The longest payload a plugin may send
/// ([ADR 0202](../../../docs/adr/0202-custom-payload-limit.md)).
const MAX_PAYLOAD: usize = 32_767;

fn payload(channel: &str, data: &[u8]) -> Result<ClientOp, ContractError> {
    identifier(channel)?;
    if data.len() > MAX_PAYLOAD {
        return Err(failed(format!(
            "a payload is at most {MAX_PAYLOAD} bytes, not {}",
            data.len()
        )));
    }
    Ok(ClientOp::Show(PlayerCommand::Payload {
        channel: channel.to_owned(),
        data: data.to_vec(),
    }))
}

fn identifier(name: &str) -> Result<(), ContractError> {
    if is_identifier(name) {
        Ok(())
    } else {
        Err(failed(format!("`{name}` is not a `namespace:path`")))
    }
}

/// `x y z yaw pitch`, all finite.
fn teleport(text: &str) -> Result<ClientOp, ContractError> {
    let n: Vec<f64> = text
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<_, _>>()
        .map_err(|_| failed(format!("`{text}` is not `x y z yaw pitch`")))?;
    let [x, y, z, yaw, pitch] = n.as_slice() else {
        return Err(failed(format!("`{text}` is not `x y z yaw pitch`")));
    };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a rotation is an f32 on the wire"
    )]
    let rotation = [*yaw as f32, *pitch as f32];
    Ok(ClientOp::Teleport {
        position: [*x, *y, *z],
        rotation,
    })
}
