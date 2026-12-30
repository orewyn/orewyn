//! The messages of players that a plugin can still send on
//! ([ADR-2623](../../../../../docs/adr/ADR-2623-command-messages-are-signed.md)).

use std::collections::VecDeque;
use std::sync::PoisonError;

use uuid::Uuid;

use crate::kernel::worlds::{Op, Sender, Worlds};
use crate::model::{ChatMessage, PlayerCommand};

/// How many are kept. A signed message holds up to 21 signatures of 256
/// bytes, so this is at most 6 MiB.
const KEPT: usize = 1024;

/// The newest messages that plugins were told of, each with its sender.
#[derive(Debug, Default)]
pub(super) struct RecentMessages(VecDeque<(Uuid, ChatMessage)>);

impl Worlds {
    /// Keeps a message of `sender`, and forgets the oldest one of too many.
    pub(crate) fn keep_message(&self, sender: Uuid, message: &ChatMessage) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = &mut queue.recent.0;
        if kept.len() >= KEPT {
            kept.pop_front();
        }
        kept.push_back((sender, message.clone()));
    }

    /// Asks to take a signed message off the chat of every player.
    ///
    /// # Errors
    ///
    /// The message is unsigned, or no longer kept.
    pub fn delete_chat(&self, by: &Sender<'_>, id: Uuid) -> Result<(), String> {
        let kept = self.kept_message(id);
        let (_, message) = kept.ok_or("the message is unknown or too old")?;
        let signed = message.signed.ok_or("the message is not signed")?;
        let command = Box::new(PlayerCommand::DeleteChat(signed.signature));
        let entity = None;
        self.push(by, Op::Tell { entity, command })
    }

    /// The sender and the message with this ID, if it is still kept.
    #[must_use]
    pub fn kept_message(&self, id: Uuid) -> Option<(Uuid, ChatMessage)> {
        let queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let mut kept = queue.recent.0.iter().rev();
        kept.find(|(_, m)| m.id == id).cloned()
    }
}
