//! The plugins of the instance
//! ([ADR-3740](../../../../../docs/adr/ADR-3740-orewyns-own-management-methods.md)).

use serde_json::{Value, json};

use crate::instance::redact;
use crate::model::PluginStatus;
use crate::model::access::Access;

/// `plugins` for a client. A reason is text of a plugin or of an error, so it
/// loses the secrets and the addresses that it quotes.
fn told(plugins: &[PluginStatus]) -> Value {
    let mut plugins = plugins.to_vec();
    for plugin in &mut plugins {
        plugin.reason = plugin.reason.as_deref().map(redact::text);
    }
    json!(plugins)
}

pub(super) fn list(access: &Access) -> Value {
    told(&access.plugins())
}

/// The parameter of `orewyn:notification/plugins/changed`.
pub(super) fn change(plugins: &[PluginStatus], refused: Option<&str>) -> Value {
    let mut change = json!({ "plugins": told(plugins) });
    if let Some(why) = refused {
        change["refused"] = json!(redact::text(why));
    }
    change
}
