//! Following the log: `orewyn:log/subscribe`, its end, and their notifications.

use crate::net::jsonrpc::RpcError;
use serde::Deserialize;
use serde_json::Value;
use tracing::level_filters::LevelFilter;

use super::Links;
use crate::instance::logging::follow::Wanted;

#[derive(Deserialize)]
struct Filter {
    level: String,
    plugin: Option<String>,
}

pub(super) fn subscribe(links: &Links, param: Option<Value>) -> Result<Value, RpcError> {
    let filter: Filter = serde_json::from_value(param.unwrap_or_default())
        .map_err(|e| RpcError::invalid_params(e.to_string()))?;
    let level = match filter.level.as_str() {
        "error" => LevelFilter::ERROR,
        "warn" => LevelFilter::WARN,
        "info" => LevelFilter::INFO,
        "debug" => LevelFilter::DEBUG,
        "trace" => LevelFilter::TRACE,
        other => {
            return Err(RpcError::invalid_params(format!(
                "Not a log level: {other}"
            )));
        }
    };
    let wanted = Wanted {
        level,
        plugin: filter.plugin,
    };
    Ok(Value::Bool(links.follow.start(wanted)))
}

pub(super) fn unsubscribe(links: &Links) -> Value {
    Value::Bool(links.follow.stop())
}
