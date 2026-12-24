//! The handshake state: one packet that says what the client wants.

use crate::protocol::generated::handshake::Serverbound;
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::generated::types::Intent;
use crate::protocol::marker;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, frame_limit};

/// Where the connection goes after the handshake.
pub(crate) enum Next {
    /// A server list ping.
    Status(Io<marker::Status>, Intention),
    /// A login, with the handshake for its protocol version and intent.
    Login(Io<marker::Login>, Intention),
}

/// Reads the handshake and moves to the state it asks for.
pub(crate) async fn run(
    mut io: Io<marker::Handshake>,
    ctx: &EdgeContext,
) -> Result<Next, EdgeError> {
    let packet = io
        .recv(
            ctx.settings.handshake_timeout,
            "the handshake",
            Serverbound::decode,
        )
        .await?;
    let Serverbound::Intention(hello) = packet;
    Ok(match hello.intention {
        Intent::Status if !ctx.settings.access.live().status_replies() => {
            return Err(EdgeError::Refused("status replies are off".into()));
        }
        Intent::Status => Next::Status(io.into_state(frame_limit::BEFORE_CONFIGURATION), hello),
        _ => Next::Login(io.into_state(frame_limit::BEFORE_CONFIGURATION), hello),
    })
}
