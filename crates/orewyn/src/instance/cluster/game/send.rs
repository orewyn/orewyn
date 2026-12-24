//! What a game instance sends to its proxy.

use tokio::sync::mpsc;

use super::super::protocol::{self, ToProxy, command_messages};
use super::others::Introductions;
use crate::model::PlayerCommand;
use crate::net::link::{LinkError, LinkSender};

/// Sends what the kernel wants one player's client to show. While the link is
/// full, the player's own queue fills and the kernel holds back, as it does for
/// a slow client.
pub(super) async fn send_commands(
    session: u64,
    mut commands: mpsc::Receiver<PlayerCommand>,
    sender: LinkSender,
    mut others: Introductions,
) -> u64 {
    while let Some(command) = commands.recv().await {
        if !protocol::has_command(sender.version(), &command) {
            tracing::warn!("the proxy is too old for a system message, which was left out");
            continue;
        }
        let (before, after) = if sender.version() >= protocol::OTHER_PROXIES {
            (others.before(&command), others.after(&command))
        } else {
            (Vec::new(), Vec::new())
        };
        let messages = before.into_iter().chain(command_messages(session, command));
        for message in messages.chain(after) {
            if send(&sender, &message).await.is_err() {
                return session;
            }
        }
    }
    let _ = send(&sender, &ToProxy::Closed { session }).await;
    session
}

/// Queues one message. A message that cannot be written or is too long is
/// logged and left out; an error means that the link is gone.
pub(super) async fn send(sender: &LinkSender, message: &ToProxy) -> Result<(), LinkError> {
    let bytes = match protocol::encode(message) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::error!("a message to the proxy was left out: {e}");
            return Ok(());
        }
    };
    match sender.send(bytes).await {
        Err(e @ LinkError::BadMessageLength { .. }) => {
            tracing::error!("a message to the proxy was left out: {e}");
            Ok(())
        }
        other => other,
    }
}
