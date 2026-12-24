//! `serversettings/<name>` and `/set` for the settings that can change while
//! the instance runs. The kernel holds the change, so a replay sees it.

use crate::model::{Difficulty, GameMode, ManagementCall, ManagementReply, Setting, SettingName};
use crate::net::jsonrpc::RpcError;
use serde_json::{Value, json};

use super::Links;
use super::lists::wrong_reply;
use super::methods::ask;
use crate::config::play::BROADCAST_RANGE;

/// The longest MOTD: the server list answer has a limit of its own.
const LONGEST_MOTD: usize = 4096;
/// The bounds of `worlds.view-distance`.
const VIEW_DISTANCES: std::ops::RangeInclusive<u32> = 2..=32;
const MOST_PLAYERS: u32 = i32::MAX.unsigned_abs();
const MOST_MINUTES: u32 = i32::MAX.unsigned_abs();
const MOST_SECONDS: u32 = i32::MAX.unsigned_abs();
const MOST_BLOCKS: u32 = i32::MAX.unsigned_abs();

async fn answer(links: &Links, call: ManagementCall) -> Result<Value, RpcError> {
    let ManagementReply::Setting(setting) = ask(&links.kernel, call).await? else {
        return Err(wrong_reply());
    };
    Ok(match setting {
        Setting::Motd(v) => json!(v),
        Setting::MaxPlayers(v)
        | Setting::ViewDistance(v)
        | Setting::PlayerIdleTimeout(v)
        | Setting::OperatorUserPermissionLevel(v)
        | Setting::PauseWhenEmptySeconds(v)
        | Setting::SpawnProtectionRadius(v)
        | Setting::EntityBroadcastRange(v)
        | Setting::SimulationDistance(v) => json!(v),
        Setting::GameMode(v) => json!(v.name()),
        Setting::UseAllowlist(v)
        | Setting::AcceptTransfers(v)
        | Setting::EnforceAllowlist(v)
        | Setting::StatusReplies(v)
        | Setting::HideOnlinePlayers(v)
        | Setting::AllowFlight(v)
        | Setting::ForceGameMode(v)
        | Setting::Autosave(v) => json!(v),
    })
}

fn number(value: &Value, name: &str, min: u32, max: u32) -> Result<u32, RpcError> {
    let number = value.as_i64().and_then(|n| u32::try_from(n).ok());
    number
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| RpcError::invalid_params(format!("{name} is {min} to {max}, not {value}")))
}

fn flag(value: &Value) -> Result<bool, RpcError> {
    value
        .as_bool()
        .ok_or_else(|| RpcError::invalid_params(format!("Not a boolean: {value}")))
}

/// The setting that `value` asks for, within its limits.
fn wanted(name: SettingName, value: &Value) -> Result<Setting, RpcError> {
    Ok(match name {
        SettingName::Motd => {
            let text = value.as_str().filter(|t| t.len() <= LONGEST_MOTD);
            let data = format!("the message of the day has at most {LONGEST_MOTD} bytes");
            Setting::Motd(
                text.ok_or_else(|| RpcError::invalid_params(data))?
                    .to_owned(),
            )
        }
        SettingName::MaxPlayers => {
            Setting::MaxPlayers(number(value, "max_players", 0, MOST_PLAYERS)?)
        }
        SettingName::UseAllowlist => Setting::UseAllowlist(flag(value)?),
        SettingName::AcceptTransfers => Setting::AcceptTransfers(flag(value)?),
        SettingName::ViewDistance => {
            let (min, max) = VIEW_DISTANCES.into_inner();
            Setting::ViewDistance(number(value, "view_distance", min, max)?)
        }
        SettingName::EnforceAllowlist => Setting::EnforceAllowlist(flag(value)?),
        SettingName::StatusReplies => Setting::StatusReplies(flag(value)?),
        SettingName::HideOnlinePlayers => Setting::HideOnlinePlayers(flag(value)?),
        SettingName::PlayerIdleTimeout => {
            Setting::PlayerIdleTimeout(number(value, "player_idle_timeout", 0, MOST_MINUTES)?)
        }
        SettingName::OperatorUserPermissionLevel => Setting::OperatorUserPermissionLevel(number(
            value,
            "operator_user_permission_level",
            0,
            4,
        )?),
        SettingName::PauseWhenEmptySeconds => Setting::PauseWhenEmptySeconds(number(
            value,
            "pause_when_empty_seconds",
            0,
            MOST_SECONDS,
        )?),
        SettingName::SpawnProtectionRadius => Setting::SpawnProtectionRadius(number(
            value,
            "spawn_protection_radius",
            0,
            MOST_BLOCKS,
        )?),
        SettingName::AllowFlight => Setting::AllowFlight(flag(value)?),
        SettingName::GameMode => {
            let mode = value.as_str().and_then(GameMode::parse);
            let data = format!("Not a game mode: {value}");
            Setting::GameMode(mode.ok_or_else(|| RpcError::invalid_params(data))?)
        }
        SettingName::ForceGameMode => Setting::ForceGameMode(flag(value)?),
        SettingName::EntityBroadcastRange => {
            let (min, max) = BROADCAST_RANGE.into_inner();
            Setting::EntityBroadcastRange(number(value, "entity_broadcast_range", min, max)?)
        }
        SettingName::SimulationDistance => {
            let (min, max) = VIEW_DISTANCES.into_inner();
            Setting::SimulationDistance(number(value, "simulation_distance", min, max)?)
        }
        SettingName::Autosave => Setting::Autosave(flag(value)?),
    })
}

pub(super) async fn get(links: &Links, name: SettingName) -> Result<Value, RpcError> {
    answer(links, ManagementCall::Setting(name)).await
}

async fn answer_difficulty(links: &Links, call: ManagementCall) -> Result<Value, RpcError> {
    let ManagementReply::Difficulty(difficulty) = ask(&links.kernel, call).await? else {
        return Err(wrong_reply());
    };
    Ok(json!(difficulty.name()))
}

pub(super) async fn difficulty(links: &Links) -> Result<Value, RpcError> {
    answer_difficulty(links, ManagementCall::Difficulty(None)).await
}

pub(super) async fn set_difficulty(links: &Links, param: Option<Value>) -> Result<Value, RpcError> {
    let value = param.unwrap_or_default();
    let difficulty = value.as_str().and_then(Difficulty::parse);
    let data = format!("Not a difficulty: {value}");
    let difficulty = difficulty.ok_or_else(|| RpcError::invalid_params(data))?;
    answer_difficulty(links, ManagementCall::Difficulty(Some(difficulty))).await
}

pub(super) async fn set(
    links: &Links,
    name: SettingName,
    param: Option<Value>,
) -> Result<Value, RpcError> {
    let setting = wanted(name, &param.unwrap_or_default())?;
    answer(links, ManagementCall::SetSetting(setting)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_out_of_range_names_the_limit() {
        for (name, value, says) in [
            (
                SettingName::ViewDistance,
                json!(33),
                "view_distance is 2 to 32",
            ),
            (
                SettingName::ViewDistance,
                json!(1),
                "view_distance is 2 to 32",
            ),
            (
                SettingName::MaxPlayers,
                json!(-1),
                "max_players is 0 to 2147483647",
            ),
            (
                SettingName::Motd,
                json!("x".repeat(4097)),
                "at most 4096 bytes",
            ),
        ] {
            let data = wanted(name, &value).unwrap_err().data.unwrap_or_default();
            assert!(data.contains(says), "{data}");
        }
    }
}
