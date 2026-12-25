//! The game instance's part of the chat of the cluster, and what else one
//! service link takes from the other instances
//! ([ADR i1156](../../../../docs/adr/i1156-chat-goes-through-the-service-instance.md)).

use tokio::sync::mpsc;

use super::calls::Calls;
use super::service::messages::FromService;
use super::shared_lists::Incoming;
use crate::model::{EdgeLink, Text};

/// The chat lines to and from the kernel, across every link.
pub(super) struct Chat {
    said: mpsc::Receiver<Text>,
    kernel: EdgeLink,
}

impl Chat {
    pub(super) const fn new(said: mpsc::Receiver<Text>, kernel: EdgeLink) -> Self {
        Self { said, kernel }
    }

    /// The next line that the kernel showed.
    pub(super) async fn next(&mut self) -> Option<Text> {
        self.said.recv().await
    }

    /// Drops what was said while there was no link: chat that comes late is
    /// worse than chat that does not come.
    pub(super) fn forget(&mut self) {
        while self.said.try_recv().is_ok() {}
    }
}

/// What one link shares with the other game instances.
pub(super) struct Peers<'a> {
    lists: Incoming<'a>,
    pub(super) chat: &'a mut Chat,
    pub(super) calls: &'a mut Calls,
}

impl<'a> Peers<'a> {
    pub(super) const fn new(lists: Incoming<'a>, chat: &'a mut Chat, calls: &'a mut Calls) -> Self {
        Self { lists, chat, calls }
    }

    /// Takes a message that answers no write and no claim.
    pub(super) async fn take(&mut self, message: FromService) {
        match message {
            FromService::Shared { key, value } => self.lists.entry(key, value),
            FromService::AllShared => self.lists.all_sent(),
            FromService::Chat { line } => self.chat.kernel.cluster_chat(line),
            FromService::Wanted { key } => self.lists.wanted(&key),
            FromService::Answered { id, answer } => self.calls.answered(id, answer).await,
            FromService::Written { .. } | FromService::Claimed { .. } => {}
        }
    }
}
