//! The messages of players: sending one of a command on with its signature,
//! and removing a signed one from the chat.
//!
//! A command with an `<x:message>` argument gets the ID of the message from
//! [`crate::cmd::Command::message`], and `Ctx::send_player_message` shows it
//! to a reader:
//!
//! ```
//! use orewyn::message::{MessageLine, MessageType};
//! use orewyn::prelude::*;
//!
//! let name = Text::plain("Ann");
//! let line = MessageLine {
//!     kind: MessageType::Say,
//!     name: &name,
//!     target: None,
//!     text: "hi",
//! };
//! assert_eq!(line.text, "hi");
//! ```

use crate::text::Text;

/// The chat types of vanilla for a message of a command, which say how the
/// reader's client shows it.
// closed: the chat types of vanilla's commands
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageType {
    /// `/say`: `[name] message`.
    Say,
    /// `/me`: `* name message`.
    Emote,
    /// What the receiver of a private message reads: `name whispers to you: message`.
    Incoming,
    /// What the sender of a private message reads: `You whisper to target: message`.
    Outgoing,
    /// What a team reads of `/teammsg`: `target <name> message`.
    TeamIncoming,
    /// What the sender of `/teammsg` reads: `-> target <name> message`.
    TeamOutgoing,
}

/// A player's message of a command, as one reader gets it.
#[derive(Debug, Clone, Copy)]
pub struct MessageLine<'a> {
    /// The chat type.
    pub kind: MessageType,
    /// The name it shows: the sender's.
    pub name: &'a Text,
    /// The other side: who a private message goes to, or the team.
    pub target: Option<&'a Text>,
    /// The message. While it is what the player typed, the client gets their
    /// signature with it. A changed text arrives without one.
    pub text: &'a str,
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::ToString;

    use super::MessageLine;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::text::Text;
    use crate::uuid::Uuid;
    use crate::world::host::chat::moderate;
    use crate::world::host::players::message as players;

    impl Ctx {
        /// Removes a signed chat message from the chat of every player of the
        /// instance who got it signed. `message` is the ID of
        /// [`crate::events::PlayerChat`] or [`crate::cmd::Command::message`].
        /// Needs `host:chat/moderate`.
        ///
        /// # Errors
        ///
        /// When the message is unsigned, unknown or too old.
        pub fn delete_chat_message(&mut self, message: &str) -> Result<(), Error> {
            Ok(moderate::delete(message)?)
        }

        /// Shows `reader` the message of a command, such as the one of a
        /// private message. `message` is [`crate::cmd::Command::message`].
        /// Needs `host:players/message`.
        ///
        /// # Errors
        ///
        /// When the handle is stale, or the instance no longer keeps the
        /// message.
        pub fn send_player_message(
            &mut self,
            reader: PlayerHandle,
            message: Uuid,
            line: &MessageLine<'_>,
        ) -> Result<(), Error> {
            let target = line.target.map(Text::to_wire).unwrap_or_default();
            Ok(players::relay(
                reader.to_wit(),
                &message.to_string(),
                line.kind as u8,
                &line.name.to_wire(),
                &target,
                line.text,
            )?)
        }
    }
}
