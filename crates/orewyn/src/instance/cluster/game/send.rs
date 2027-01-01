//! What a game instance sends to its proxy.

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::super::protocol::{self, ToProxy, command_messages};
use super::others::Introductions;
use crate::model::{PlayerCommand, Text};
use crate::net::link::{LinkError, LinkSender};

/// Sends what the kernel wants one player's client to show. While the link is
/// full, the player's own queue fills and the kernel holds back, as it does for
/// a slow client.
pub(super) async fn send_commands(
    session: u64,
    mut commands: mpsc::Receiver<PlayerCommand>,
    sender: LinkSender,
    mut others: Introductions,
    replaced: CancellationToken,
) -> u64 {
    while let Some(command) = commands.recv().await {
        let command = match command {
            PlayerCommand::Chat(chat) if sender.version() < protocol::SIGNED_CHAT => {
                PlayerCommand::Message(chat.line)
            }
            PlayerCommand::Chat(mut chat) if sender.version() < protocol::COMMAND_CHAT => {
                // Without its author, the line shows as it reads.
                chat.by = chat.by.filter(|_| chat.command.is_none());
                PlayerCommand::Chat(chat)
            }
            PlayerCommand::ProxyTree(tree, _) if sender.version() < protocol::PROXY_TREES => {
                PlayerCommand::CommandTree(tree)
            }
            command => command,
        };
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
    if replaced.is_cancelled() {
        kick(&sender, session, duplicate_login()).await;
    }
    let _ = send(&sender, &ToProxy::Closed { session }).await;
    session
}

/// Why a player whose newer login took over is disconnected.
pub(super) fn duplicate_login() -> Text {
    Text::translated("multiplayer.disconnect.duplicate_login")
}

pub(super) async fn kick(sender: &LinkSender, session: u64, why: Text) {
    for message in command_messages(session, PlayerCommand::Kick(why)) {
        // A link that is gone ends the stay by itself.
        let _ = send(sender, &message).await;
    }
}

/// Queues one message. A message that cannot be written or is too long is
/// logged and left out; an error means that the link is gone.
pub(super) async fn send(sender: &LinkSender, message: &ToProxy) -> Result<(), LinkError> {
    let bytes = match protocol::encode(message) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::error!(exception.message = %e, "a message to the proxy was left out");
            return Ok(());
        }
    };
    match sender.send(bytes).await {
        Err(e @ LinkError::BadMessageLength { .. }) => {
            tracing::error!(exception.message = %e, "a message to the proxy was left out");
            Ok(())
        }
        other => other,
    }
}
