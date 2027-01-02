//! The plugin profiler: the run that the `profiler` command and plugins start and stop.

use crate::model::operations::{Profile, ProfileRow};
use crate::model::{ManagementCall, ManagementReply};
use crate::net::jsonrpc::RpcError;
use serde_json::{Value, json};

use super::Links;
use super::lists::wrong_reply;
use super::methods::ask;

async fn call(links: &Links, run: Option<bool>) -> Result<ManagementReply, RpcError> {
    match ask(&links.kernel, ManagementCall::Profiler(run)).await? {
        ManagementReply::Refused(why) => Err(RpcError::invalid_request(Some(why))),
        reply => Ok(reply),
    }
}

/// Reads whether a run is on, or starts one.
pub(super) async fn running(links: &Links, start: Option<bool>) -> Result<Value, RpcError> {
    match call(links, start).await? {
        ManagementReply::Profiling(running) => Ok(Value::Bool(running)),
        _ => Err(wrong_reply()),
    }
}

pub(super) async fn stop(links: &Links) -> Result<Value, RpcError> {
    match call(links, Some(false)).await? {
        ManagementReply::Profile(profile) => Ok(report(&profile)),
        _ => Err(wrong_reply()),
    }
}

fn report(profile: &Profile) -> Value {
    let rows: Vec<Value> = profile.rows.iter().map(row).collect();
    json!({ "ticks": profile.ticks, "plugins": rows })
}

fn row(row: &ProfileRow) -> Value {
    json!({
        "id": row.plugin,
        "totalMicros": row.total_micros,
        "longestMicros": row.longest_micros,
        "calls": row.calls,
        "memoryBytes": row.memory_bytes,
        "traps": row.traps,
    })
}
