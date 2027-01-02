//! The host contract `host:clients`: a player's game mode and abilities,
//! kicks, teleports and the camera of a spectator
//! ([ADR-0089](../../../docs/adr/ADR-0089-host-clients-and-the-setback-rule.md)).

use crate::kernel::{ClientOp, Facing, Sender, ViewAsk, Worlds};
use crate::model::{GameMode, PlayerCommand};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_display;
use crate::plugin::host::host_entities::any::uuid;
use crate::plugin::host::host_worlds::done;
use crate::plugin::is_identifier;

mod travel;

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
        ("host:clients/read", "client-info", []) => return Ok(Value::Str(row.info.to_text())),
        ("host:clients/read", "view-distance", []) => return Ok(Value::U32(row.view_distance)),
        ("host:clients/read", "latency", []) => {
            let ms = row
                .latency
                .map_or(-1, |ms| i32::try_from(ms).unwrap_or(i32::MAX));
            return Ok(Value::S32(ms));
        }
        ("host:clients/read", "riding", []) => {
            let ride = row.ride.as_ref().map(crate::model::Ride::to_text);
            return Ok(Value::Str(ride.unwrap_or_default()));
        }
        ("host:clients/read", "spectating", []) => {
            let target = row.camera.map(|uuid| uuid.simple().to_string());
            return Ok(Value::Str(target.unwrap_or_default()));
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
        ("host:clients/manage", "kick", [Value::Bytes(reason)]) => {
            ClientOp::Kick(host_display::text(worlds, reason)?)
        }
        ("host:clients/manage", "set-view-distance", [Value::U32(chunks)]) => {
            view_distance(by, Some(*chunks))?
        }
        ("host:clients/manage", "clear-view-distance", []) => view_distance(by, None)?,
        ("host:clients/manage", "set-game-mode", [Value::Str(mode)]) => ClientOp::GameMode(
            GameMode::parse(mode).ok_or_else(|| failed(format!("no game mode `{mode}`")))?,
        ),
        ("host:clients/manage", "set-camera", [Value::Str(target)]) => {
            ClientOp::Camera(Some(uuid(target)?))
        }
        ("host:clients/manage", "reset-camera", []) => ClientOp::Camera(None),
        (
            "host:clients/manage",
            "look-at-entity",
            [
                Value::Bool(from_eyes),
                Value::Str(target),
                Value::Bool(eyes),
            ],
        ) => {
            let target = Facing::Entity {
                uuid: uuid(target)?,
                eyes: *eyes,
            };
            ClientOp::Turn(ViewAsk::Face {
                from_eyes: *from_eyes,
                target,
            })
        }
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
        (_, f, _) => return Err(bad(f)),
    };
    done(worlds.client_op(by, player, op))
}

fn view_distance(by: &Sender<'_>, chunks: Option<u32>) -> Result<ClientOp, ContractError> {
    if let Some(c) = chunks.filter(|c| !(2..=32).contains(c)) {
        return Err(failed(format!("a view distance is 2 to 32, not {c}")));
    }
    Ok(ClientOp::ViewDistance {
        plugin: by.plugin.to_owned(),
        chunks,
    })
}

/// The longest payload a plugin may send
/// ([ADR-0153](../../../docs/adr/ADR-0153-custom-payload-limit.md)).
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
