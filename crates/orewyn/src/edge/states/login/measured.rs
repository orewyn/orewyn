//! A login with its span and its place in the metrics.

use std::sync::Arc;

use tracing::Instrument as _;
use tracing::field::{Empty, display};

use super::outcome::Outcome;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::model::ConnectionInfo;
use crate::net::Admission;
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::marker;
use crate::telemetry::spans;

/// Runs the login of [`super::run`], and tells how long it took and how it ended.
pub(crate) async fn measured(
    io: Io<marker::Login>,
    hello: &Intention,
    connection: ConnectionInfo,
    admission: Admission,
    ctx: &Arc<EdgeContext>,
) -> Result<Outcome, EdgeError> {
    let timer = ctx.link.instruments.login();
    let span = tracing::info_span!(
        parent: None,
        "player.login",
        otel.kind = "server",
        network.peer.address = %connection.remote_ip,
        user.name = Empty,
        user.id = Empty,
        error.type = Empty,
        otel.status_code = Empty,
    );
    let outcome = super::run(io, hello, connection, admission, ctx)
        .instrument(span.clone())
        .await;
    let error = outcome.as_ref().err().map(EdgeError::class);
    timer.ended(error);
    spans::failed(&span, error);
    let profile = match &outcome {
        Ok(Outcome::Game(player)) => &player.profile,
        Ok(Outcome::External(there)) => &there.profile,
        Err(_) => return outcome,
    };
    span.record("user.name", display(&profile.name));
    span.record("user.id", display(&profile.id));
    outcome
}
