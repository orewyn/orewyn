//! `orewyn:worlds`: the loaded worlds and the game rules of each
//! ([ADR-3748](../../../../../docs/adr/ADR-3748-game-rules-of-every-world-over-management.md)).

use crate::model::management::WorldStatus;
use crate::model::{ManagementCall, ManagementReply, RuleState};
use crate::net::jsonrpc::RpcError;
use serde_json::{Value, json};

use super::Links;
use super::lists::wrong_reply;
use super::methods::ask;
use super::rules::{self, change};

fn told(world: &WorldStatus) -> Value {
    json!({
        "id": world.id,
        "dimension": world.dimension,
        "players": world.players,
        "loadedChunks": world.loaded_chunks,
        "time": world.time,
        "weather": world.weather,
        "difficulty": world.difficulty.name(),
    })
}

pub(super) async fn list(links: &Links) -> Result<Value, RpcError> {
    match ask(&links.kernel, ManagementCall::Worlds).await? {
        ManagementReply::Worlds(worlds) => Ok(worlds.iter().map(told).collect()),
        _ => Err(wrong_reply()),
    }
}

/// The world that a parameter names: the parameter itself, or its `world`.
fn world(param: &Value) -> Result<String, RpcError> {
    let named = param.get("world").unwrap_or(param).as_str();
    let named = named.ok_or_else(|| RpcError::invalid_params("no world is named"))?;
    Ok(named.to_owned())
}

pub(super) async fn game_rules(links: &Links, param: Option<Value>) -> Result<Value, RpcError> {
    let world = world(&param.unwrap_or_default())?;
    let rules = rules::ask_rules(links, ManagementCall::WorldGameRules(world)).await?;
    Ok(rules.iter().map(rules::typed).collect())
}

pub(super) async fn update(links: &Links, param: Option<Value>) -> Result<Value, RpcError> {
    let param = param.unwrap_or_default();
    if param.get("world").is_none() {
        return Err(RpcError::invalid_params("no world is named"));
    }
    let call = ManagementCall::UpdateWorldGameRule(world(&param)?, change(&param)?);
    let changed = rules::ask_rules(links, call).await?;
    changed.first().map(rules::typed).ok_or_else(wrong_reply)
}

/// The parameter of `orewyn:notification/worlds/gamerules/updated`.
pub(super) fn rule_change(worlds: &[String], rule: &RuleState) -> Value {
    json!({ "worlds": worlds, "gamerule": rules::typed(rule) })
}
