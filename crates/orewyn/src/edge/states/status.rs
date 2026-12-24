//! The status state: the server list entry and the ping.

use crate::model::{StatusRequest, StatusView, Text};
use crate::protocol::generated::status::Serverbound;
use crate::protocol::generated::status::clientbound::{PongResponse, StatusResponse};
use crate::protocol::{JsonText, PROTOCOL_VERSION, VERSION_NAME, marker};
use base64::Engine as _;
use serde_json::{Value, json};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::text::component;

/// Answers one status request and one ping, then closes, as vanilla does.
pub(crate) async fn run(
    mut io: Io<marker::Status>,
    ctx: &EdgeContext,
    connection: crate::model::ConnectionInfo,
) -> Result<(), EdgeError> {
    let timeout = ctx.settings.handshake_timeout;
    let mut answered = false;
    #[cfg(debug_assertions)]
    let mut sent = None;
    loop {
        match io
            .recv(timeout, "a status request", Serverbound::decode)
            .await?
        {
            Serverbound::StatusRequest(_) if !answered => {
                answered = true;
                let view = decide(ctx, &connection).await;
                let status = JsonText::from_value(&status_json(&view))
                    .map_err(|_| EdgeError::Unexpected("status JSON over the limit"))?;
                #[cfg(debug_assertions)]
                {
                    sent = Some(status.clone());
                }
                io.send(&StatusResponse { status }).await?;
            }
            Serverbound::PingRequest(ping) => {
                io.send(&PongResponse { time: ping.time }).await?;
                // A test-only setting of debug builds: the gate test makes the answer
                // twice as large to see that the counter check fails on it.
                #[cfg(debug_assertions)]
                if let (Some(status), true) = (
                    sent.take(),
                    std::env::var_os("OREWYN_TEST_DOUBLE_STATUS").is_some(),
                ) {
                    let _ = io.send(&StatusResponse { status }).await;
                }
                io.close().await;
                return Ok(());
            }
            _ => return Err(EdgeError::Unexpected("second status request")),
        }
    }
}

/// The defaults, then the decisions of the plugins on top.
async fn decide(ctx: &EdgeContext, connection: &crate::model::ConnectionInfo) -> StatusView {
    let defaults = defaults(ctx);
    let request = StatusRequest {
        connection: connection.clone(),
        online: ctx.online(),
        defaults: defaults.clone(),
    };
    defaults.decided(ctx.link.status(request).await)
}

/// The entry the edge sends when no plugin decides anything.
pub(crate) fn defaults(ctx: &EdgeContext) -> StatusView {
    let s = &ctx.settings;
    StatusView {
        motd: Text::plain(s.access.live().motd()),
        version_name: VERSION_NAME.to_owned(),
        protocol: PROTOCOL_VERSION,
        online: ctx.online(),
        max: s.access.live().max_players(),
        sample: Vec::new(),
        favicon: s.favicon.clone(),
    }
}

/// The server list entry as JSON.
pub(crate) fn status_json(view: &StatusView) -> Value {
    let sample: Vec<Value> = view
        .sample
        .iter()
        .map(|e| json!({ "name": e.name, "id": e.uuid.to_string() }))
        .collect();
    let mut status = json!({
        "version": { "name": view.version_name, "protocol": view.protocol },
        "players": { "max": view.max, "online": view.online, "sample": sample },
        "description": component(&view.motd),
        "enforcesSecureChat": false,
    });
    if let (Some(png), Some(map)) = (&view.favicon, status.as_object_mut()) {
        let b64 = base64::engine::general_purpose::STANDARD.encode(png);
        map.insert(
            "favicon".to_owned(),
            Value::String(format!("data:image/png;base64,{b64}")),
        );
    }
    status
}
