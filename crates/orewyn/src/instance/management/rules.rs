//! `gamerules` and `gamerules/update`: the rules of the default world.

use crate::model::{ManagementCall, ManagementReply, RuleData, RuleState};
use crate::net::jsonrpc::RpcError;
use orewyn_shared::world::game_rules::{GameRule, RuleKind};
use serde_json::{Value, json};

use super::Links;
use super::lists::wrong_reply;
use super::methods::ask;

/// One rule as the protocol writes it: vanilla's `typed_game_rule`.
pub(super) fn typed(state: &RuleState) -> Value {
    let kind = GameRule::from_id(&state.key).map(RuleState::kind_name);
    let value = match state.value {
        RuleData::Bool(b) => json!(b),
        RuleData::Int(i) => json!(i),
    };
    json!({ "key": state.key, "type": kind, "value": value })
}

pub(super) async fn ask_rules(
    links: &Links,
    call: ManagementCall,
) -> Result<Vec<RuleState>, RpcError> {
    match ask(&links.kernel, call).await? {
        ManagementReply::Rules(rules) => Ok(rules),
        ManagementReply::Refused(why) => Err(RpcError::invalid_params(why)),
        _ => Err(wrong_reply()),
    }
}

pub(super) async fn list(links: &Links) -> Result<Value, RpcError> {
    let rules = ask_rules(links, ManagementCall::GameRules).await?;
    Ok(rules.iter().map(typed).collect())
}

/// The change that vanilla's `untyped_game_rule` asks for. A whole number may
/// come as a string; the kernel checks the bounds.
pub(super) fn change(param: &Value) -> Result<RuleState, RpcError> {
    let key = param.get("key").and_then(Value::as_str);
    let key = key.ok_or_else(|| RpcError::invalid_params("the game rule has no key"))?;
    let rule = RuleState::rule_of(key)
        .ok_or_else(|| RpcError::invalid_params(format!("Unknown game rule: {key}")))?;
    let value = param.get("value").unwrap_or(&Value::Null);
    let read = match rule.kind() {
        RuleKind::Bool { .. } => value.as_bool().map(RuleData::Bool),
        RuleKind::Int { .. } => value
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .or_else(|| value.as_str()?.parse().ok())
            .map(RuleData::Int),
    };
    let read = read.ok_or_else(|| {
        let kind = RuleState::kind_name(rule);
        RpcError::invalid_params(format!("{key} takes a {kind}, not {value}"))
    })?;
    Ok(RuleState {
        key: rule.id().to_owned(),
        value: read,
    })
}

pub(super) async fn update(links: &Links, param: Option<Value>) -> Result<Value, RpcError> {
    let change = change(&param.unwrap_or_default())?;
    let changed = ask_rules(links, ManagementCall::UpdateGameRule(change)).await?;
    changed.first().map(typed).ok_or_else(wrong_reply)
}
