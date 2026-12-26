//! The log line of a connection that ended.

use std::net::SocketAddr;

use crate::edge::error::EdgeError;

/// Logs how the connection of `peer` ended. Anyone who reaches the port can
/// make one fail before login, as often as they like, so only the failure of
/// a player who `logged_in` is above `debug`
/// ([security standards](../../../../../docs/design/security.md)).
pub(super) fn log(peer: SocketAddr, result: Result<(), EdgeError>, logged_in: bool) {
    match result {
        Ok(()) => {
            tracing::debug!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                "connection ended"
            );
        }
        Err(e) if e.is_quiet() => {
            tracing::debug!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                exception.message = %e,
                "connection ended"
            );
        }
        Err(e) if !logged_in => {
            tracing::debug!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                exception.message = %e,
                "connection failed"
            );
        }
        Err(e) => {
            tracing::info!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                exception.message = %e,
                "connection failed"
            );
        }
    }
}
