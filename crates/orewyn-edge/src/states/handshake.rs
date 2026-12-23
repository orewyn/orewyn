//! The handshake state: one packet that says what the client wants.

use orewyn_protocol::generated::handshake::Serverbound;
use orewyn_protocol::generated::handshake::serverbound::Intention;
use orewyn_protocol::generated::types::Intent;
use orewyn_protocol::marker;

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::{Io, frame_limit};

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
    let Serverbound::Intention(hello) = packet else {
        return Err(EdgeError::Unexpected("in handshake"));
    };
    Ok(match hello.intention {
        Intent::Status => Next::Status(io.into_state(frame_limit::BEFORE_CONFIGURATION), hello),
        _ => Next::Login(io.into_state(frame_limit::BEFORE_CONFIGURATION), hello),
    })
}
