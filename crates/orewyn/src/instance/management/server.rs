//! The methods on the instance itself: its status, saving, stopping, system
//! messages and the heartbeat interval.

use crate::model::{ManagementCall, ManagementReply, SystemMessage};
use crate::net::jsonrpc::RpcError;
use serde_json::{Map, Value, json};

use super::Links;
use super::lists::wrong_reply;
use super::methods::ask;

/// The longest text that a client can read: its packet counts the bytes of a
/// string in 16 bits, and a byte of JSON can take two there.
const LONGEST_TEXT: usize = 32_767;

pub(super) async fn status(links: &Links) -> Result<Value, RpcError> {
    let mut status = Map::new();
    let started = links.control.started();
    status.insert("started".to_owned(), Value::Bool(started));
    if started {
        let ManagementReply::Players(players) = ask(&links.kernel, ManagementCall::Status).await?
        else {
            return Err(wrong_reply());
        };
        // Vanilla leaves an empty list out.
        if !players.is_empty() {
            status.insert("players".to_owned(), json!(players));
        }
    }
    let version = json!({
        "name": crate::version::VERSION_NAME,
        "protocol": crate::version::PROTOCOL_VERSION,
    });
    status.insert("version".to_owned(), version);
    Ok(Value::Object(status))
}

async fn done(links: &Links, call: ManagementCall) -> Result<Value, RpcError> {
    let ManagementReply::Done(done) = ask(&links.kernel, call).await? else {
        return Err(wrong_reply());
    };
    Ok(Value::Bool(done))
}

/// `flush` changes nothing: a save is written whole before it answers.
pub(super) async fn save(links: &Links) -> Result<Value, RpcError> {
    done(links, ManagementCall::Save).await
}

pub(super) async fn stop(links: &Links) -> Result<Value, RpcError> {
    done(links, ManagementCall::Stop).await
}

pub(super) async fn system_message(links: &Links, param: Option<Value>) -> Result<Value, RpcError> {
    let message: SystemMessage = serde_json::from_value(param.unwrap_or_default())
        .map_err(|e| RpcError::invalid_params(e.to_string()))?;
    // Vanilla sends nothing without a text, or to an empty list of players.
    let text = &message.message;
    let nobody = message
        .receiving_players
        .as_ref()
        .is_some_and(Vec::is_empty);
    if (text.literal.is_none() && text.translatable.is_none()) || nobody {
        return Ok(Value::Bool(false));
    }
    let mut strings = text.literal.iter().chain(&text.translatable);
    if strings.any(|s| s.len() > LONGEST_TEXT)
        || text
            .translatable_params
            .iter()
            .any(|s| s.len() > LONGEST_TEXT)
    {
        let data = format!("a text of a message has at most {LONGEST_TEXT} bytes");
        return Err(RpcError::invalid_params(data));
    }
    done(links, ManagementCall::SystemMessage(message)).await
}

pub(super) fn heartbeat(links: &Links) -> Value {
    json!(links.control.heartbeat())
}

pub(super) fn set_heartbeat(links: &Links, param: Option<&Value>) -> Result<Value, RpcError> {
    let seconds = param
        .and_then(Value::as_i64)
        .and_then(|s| i32::try_from(s).ok())
        .ok_or_else(|| RpcError::invalid_params("seconds is not a 32-bit number"))?;
    links.control.set_heartbeat(seconds);
    Ok(heartbeat(links))
}
