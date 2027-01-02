//! The backups of the instance
//! ([ADR-3742](../../../../../docs/adr/ADR-3742-backups-over-the-management-protocol.md)).

use serde_json::{Value, json};

use crate::instance::redact;
use crate::model::{ManagementCall, ManagementReply};
use crate::net::jsonrpc::RpcError;

use super::Links;
use super::lists::wrong_reply;
use super::methods::ask;

/// How one backup ended. Why it failed is the text of an error, which may
/// quote a secret or an address.
pub(super) fn end(end: &Result<String, String>) -> Value {
    match end {
        Ok(name) => json!({ "name": name }),
        Err(why) => json!({ "failed": redact::text(why) }),
    }
}

pub(super) async fn list(links: &Links) -> Result<Value, RpcError> {
    let ManagementReply::Backups(backups) = ask(&links.kernel, ManagementCall::Backups).await?
    else {
        return Err(wrong_reply());
    };
    let mut answer = json!({
        "available": backups.available,
        "running": backups.running,
        "names": &*backups.names,
    });
    if let Some(last) = &backups.last {
        answer["last"] = end(last);
    }
    Ok(answer)
}

pub(super) async fn start(links: &Links) -> Result<Value, RpcError> {
    match ask(&links.kernel, ManagementCall::StartBackup).await? {
        ManagementReply::Done(started) => Ok(json!(started)),
        ManagementReply::Refused(why) => Err(RpcError::invalid_params(why)),
        _ => Err(wrong_reply()),
    }
}
