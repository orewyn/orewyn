//! The status state: the server list entry and the ping.

use loam_protocol::generated::status::Serverbound;
use loam_protocol::generated::status::clientbound::{PongResponse, StatusResponse};
use loam_protocol::{JsonText, PROTOCOL_VERSION, VERSION_NAME, marker};
use serde_json::{Value, json};

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;

/// Answers one status request and one ping, then closes, as vanilla does.
pub(crate) async fn run(mut io: Io<marker::Status>, ctx: &EdgeContext) -> Result<(), EdgeError> {
    let timeout = ctx.settings.handshake_timeout;
    let mut answered = false;
    loop {
        match io
            .recv(timeout, "a status request", Serverbound::decode)
            .await?
        {
            Serverbound::StatusRequest(_) if !answered => {
                answered = true;
                let status = JsonText::from_value(&status_json(ctx))
                    .map_err(|_| EdgeError::Unexpected("status JSON over the limit"))?;
                io.send(&StatusResponse { status }).await?;
            }
            Serverbound::PingRequest(ping) => {
                io.send(&PongResponse { time: ping.time }).await?;
                io.close().await;
                return Ok(());
            }
            _ => return Err(EdgeError::Unexpected("second status request")),
        }
    }
}

/// The server list entry.
pub(crate) fn status_json(ctx: &EdgeContext) -> Value {
    let s = &ctx.settings;
    let mut status = json!({
        "version": { "name": VERSION_NAME, "protocol": PROTOCOL_VERSION },
        "players": { "max": s.max_players, "online": ctx.online(), "sample": [] },
        "description": { "text": s.motd },
        "enforcesSecureChat": false,
    });
    if let (Some(favicon), Some(map)) = (&s.favicon, status.as_object_mut()) {
        map.insert("favicon".to_owned(), Value::String(favicon.clone()));
    }
    status
}
