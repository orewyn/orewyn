//! The methods on players and the four access lists. The parameter is read
//! into the types of the model and the kernel does the rest.

use crate::model::access::parse_iso_time;
use crate::model::{EdgeLink, ListCall, ManagementCall, ManagementReply};
use crate::net::jsonrpc::RpcError;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::methods::ask;

/// What a method does to a list.
#[derive(Debug, Clone, Copy)]
pub(super) enum Verb {
    Get,
    Set,
    Add,
    Remove,
    Clear,
}

/// The kernel answers each call with its own kind of reply.
pub(super) fn wrong_reply() -> RpcError {
    RpcError::internal("The instance answered something else")
}

fn read<T: DeserializeOwned>(param: Option<Value>) -> Result<Vec<T>, RpcError> {
    serde_json::from_value(param.unwrap_or_default())
        .map_err(|e| RpcError::invalid_params(e.to_string()))
}

fn call<T: DeserializeOwned, K: DeserializeOwned>(
    verb: Verb,
    param: Option<Value>,
) -> Result<ListCall<T, K>, RpcError> {
    Ok(match verb {
        Verb::Get => ListCall::Get,
        Verb::Set => ListCall::Set(read(param)?),
        Verb::Add => ListCall::Add(read(param)?),
        Verb::Remove => ListCall::Remove(read(param)?),
        Verb::Clear => ListCall::Clear,
    })
}

/// Refuses an `expires` that is no instant, so that a ban never lasts for
/// ever by mistake.
fn instants<'a>(expires: impl Iterator<Item = &'a Option<String>>) -> Result<(), RpcError> {
    let mut wrong = expires.flatten().filter(|e| parse_iso_time(e).is_none());
    wrong.next().map_or(Ok(()), |e| {
        Err(RpcError::invalid_params(format!("Not an instant: {e}")))
    })
}

/// The entries that a call adds.
fn added<T, K>(call: &ListCall<T, K>) -> &[T] {
    match call {
        ListCall::Set(all) | ListCall::Add(all) => all,
        ListCall::Get | ListCall::Remove(_) | ListCall::Clear => &[],
    }
}

async fn answer(kernel: &EdgeLink, call: ManagementCall) -> Result<Value, RpcError> {
    let list = match ask(kernel, call).await? {
        ManagementReply::Players(list) => json!(list),
        ManagementReply::Kicked(list) => json!(list),
        ManagementReply::Operators(list) => json!(list),
        ManagementReply::Bans(list) => json!(list),
        ManagementReply::IpBans(list) => json!(list),
        ManagementReply::Done(_)
        | ManagementReply::Rules(_)
        | ManagementReply::Setting(_)
        | ManagementReply::Difficulty(_)
        | ManagementReply::Worlds(_)
        | ManagementReply::Backups(_)
        | ManagementReply::Pregeneration(_)
        | ManagementReply::Profiling(_)
        | ManagementReply::Profile(_)
        | ManagementReply::Refused(_) => return Err(wrong_reply()),
    };
    Ok(list)
}

pub(super) async fn players(kernel: &EdgeLink) -> Result<Value, RpcError> {
    answer(kernel, ManagementCall::Status).await
}

pub(super) async fn kick(kernel: &EdgeLink, param: Option<Value>) -> Result<Value, RpcError> {
    answer(kernel, ManagementCall::Kick(read(param)?)).await
}

pub(super) async fn allowlist(
    kernel: &EdgeLink,
    verb: Verb,
    param: Option<Value>,
) -> Result<Value, RpcError> {
    answer(kernel, ManagementCall::Allowlist(call(verb, param)?)).await
}

pub(super) async fn operators(
    kernel: &EdgeLink,
    verb: Verb,
    param: Option<Value>,
) -> Result<Value, RpcError> {
    let call = call(verb, param)?;
    let levels = added(&call)
        .iter()
        .filter_map(|o: &crate::model::OperatorEdit| o.permission_level);
    if let Some(level) = levels.into_iter().find(|l| *l > 4) {
        let data = format!("permissionLevel {level} is not 0 to 4");
        return Err(RpcError::invalid_params(data));
    }
    answer(kernel, ManagementCall::Operators(call)).await
}

pub(super) async fn bans(
    kernel: &EdgeLink,
    verb: Verb,
    param: Option<Value>,
) -> Result<Value, RpcError> {
    let call = call(verb, param)?;
    instants(
        added(&call)
            .iter()
            .map(|b: &crate::model::BanEdit| &b.expires),
    )?;
    answer(kernel, ManagementCall::Bans(call)).await
}

pub(super) async fn ip_bans(
    kernel: &EdgeLink,
    verb: Verb,
    param: Option<Value>,
) -> Result<Value, RpcError> {
    let call = call(verb, param)?;
    instants(
        added(&call)
            .iter()
            .map(|b: &crate::model::IpBanEdit| &b.expires),
    )?;
    answer(kernel, ManagementCall::IpBans(call)).await
}
