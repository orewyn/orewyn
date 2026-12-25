//! The keep-alive of play, and the end of a connection that stopped answering.

use std::time::Instant;

use crate::model::Meter;
use crate::protocol::generated::play::clientbound::KeepAlive;
use crate::protocol::marker;

use super::disconnect;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// Sends the next keep-alive, or ends a connection that stopped answering.
pub(super) async fn keep_alive(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    (start, heard): (Instant, Instant),
    (pending, meter): (&mut Option<(i64, Instant)>, &Meter),
) -> Result<(), EdgeError> {
    let after = ctx.settings.keep_alive_timeout;
    let silent = if heard.elapsed() >= after {
        // The client sends nothing at all: the read has no timer of its own.
        "a play packet"
    } else if let Some((_, sent)) = *pending {
        if sent.elapsed() < after {
            return Ok(());
        }
        "a keep-alive"
    } else {
        let id = i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX);
        io.send(&KeepAlive { id }).await?;
        *pending = Some((id, Instant::now()));
        meter.asked();
        return Ok(());
    };
    disconnect(io, "disconnect.timeout").await;
    Err(EdgeError::Timeout {
        waiting_for: silent,
        after,
    })
}
