//! The pre-generation runs
//! ([ADR-3744](../../../../../docs/adr/ADR-3744-pregeneration-over-management.md)).

use crate::model::{ManagementCall, ManagementReply, PregenerationArea, PregenerationCall};
use crate::net::jsonrpc::RpcError;
use serde::Deserialize;
use serde_json::{Value, json};

use super::Links;
use super::lists::wrong_reply;
use super::methods::ask;

/// The parameter of `orewyn:pregeneration/start`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    world: String,
    radius: Option<u32>,
    x: Option<i32>,
    z: Option<i32>,
    #[serde(default)]
    border: bool,
}

fn area(start: &Start) -> Option<PregenerationArea> {
    Some(match (start.border, start.radius, start.x, start.z) {
        (true, None, None, None) => PregenerationArea::Border,
        (false, Some(radius), None, None) => PregenerationArea::AroundSpawn(radius),
        (false, Some(radius), Some(x), Some(z)) => PregenerationArea::Around { x, z, radius },
        _ => return None,
    })
}

fn read<T: serde::de::DeserializeOwned>(param: Option<Value>) -> Result<T, RpcError> {
    serde_json::from_value(param.unwrap_or_default())
        .map_err(|e| RpcError::invalid_params(e.to_string()))
}

async fn answer(links: &Links, call: PregenerationCall) -> Result<Value, RpcError> {
    match ask(&links.kernel, ManagementCall::Pregeneration(call)).await? {
        ManagementReply::Pregeneration(runs) => Ok(json!(runs)),
        ManagementReply::Refused(why) => Err(RpcError::invalid_params(why)),
        _ => Err(wrong_reply()),
    }
}

pub(super) async fn list(links: &Links) -> Result<Value, RpcError> {
    answer(links, PregenerationCall::List).await
}

pub(super) async fn start(links: &Links, param: Option<Value>) -> Result<Value, RpcError> {
    let start: Start = read(param)?;
    let area = area(&start).ok_or_else(|| {
        RpcError::invalid_params("Give a radius, with x and z or without, or border alone")
    })?;
    let world = start.world;
    answer(links, PregenerationCall::Start { world, area }).await
}

/// `pause`, `resume` and `cancel`, which name a world.
pub(super) async fn steer(
    links: &Links,
    param: Option<Value>,
    call: fn(String) -> PregenerationCall,
) -> Result<Value, RpcError> {
    answer(links, call(read(param)?)).await
}
