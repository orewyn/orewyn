//! The disconnect that ends a login, and its reasons.

use serde_json::Value;

use super::disconnect;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::text::{component, plain, translate};
use crate::model::Text;
use crate::model::access::Refusal;
use crate::net::Admission;
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::generated::types::Intent;
use crate::protocol::{PROTOCOL_VERSION, VERSION_NAME, marker};

/// Ends a login that a kernel refused.
pub(super) async fn refused(io: &mut Io<marker::Login>, name: &str, reason: &Text) -> EdgeError {
    tracing::info!(user.name = %name, "login refused: {}", reason.to_plain());
    disconnect(io, component(reason)).await
}

/// Vanilla's message for a ban or the whitelist.
pub(super) fn access_reason(refused: Refusal) -> Value {
    match refused {
        Refusal::Banned(why) => translate("multiplayer.disconnect.banned.reason", &[&why]),
        Refusal::BannedAddress(why) => {
            translate("multiplayer.disconnect.banned_ip.reason", &[&why])
        }
        Refusal::NotWhitelisted => translate("multiplayer.disconnect.not_whitelisted", &[]),
    }
}

/// Why the client may not log in, checked before hello as vanilla does.
pub(super) fn refusal(hello: &Intention, admission: Admission, ctx: &EdgeContext) -> Option<Value> {
    if let Admission::Refused(reason) = admission {
        return Some(plain(reason));
    }
    if hello.protocol_version.0 != PROTOCOL_VERSION {
        let key = if hello.protocol_version.0 < 754 {
            "multiplayer.disconnect.outdated_client"
        } else {
            "multiplayer.disconnect.incompatible"
        };
        return Some(translate(key, &[VERSION_NAME]));
    }
    if hello.intention == Intent::Transfer && !ctx.settings.access.live().accept_transfers() {
        return Some(translate("multiplayer.disconnect.transfers_disabled", &[]));
    }
    None
}
