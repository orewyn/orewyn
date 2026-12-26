//! The game instance's part of the chat and private messages of the cluster,
//! and what else one service link takes from the other instances
//! ([ADR-0473](../../../../docs/adr/ADR-0473-chat-goes-through-the-service-instance.md),
//! [ADR-0483](../../../../docs/adr/ADR-0483-private-messages-across-instances.md)).

use std::sync::Arc;

use tokio::sync::{mpsc, watch};

use super::calls::Calls;
use super::protocol::{CHATTING, WHISPERS};
use super::service::messages::{FromService, ToService};
use super::shared_lists::Incoming;
use crate::model::{ClusterSaid, EdgeLink};
use crate::net::link::Version;

/// What goes between the kernel and the links: chat and private messages.
pub(super) struct Chat {
    said: mpsc::Receiver<ClusterSaid>,
    online: watch::Receiver<Arc<[String]>>,
    kernel: EdgeLink,
}

impl Chat {
    pub(super) fn new(said: mpsc::Receiver<ClusterSaid>, kernel: EdgeLink) -> Self {
        let online = kernel.online_players();
        Self {
            said,
            online,
            kernel,
        }
    }

    /// The names are told anew on each link.
    pub(super) fn linked(&mut self) {
        self.online.mark_changed();
    }

    /// The next message for the service instance on a link of `version`. What
    /// the link cannot carry is refused.
    pub(super) async fn next(&mut self, version: Version) -> ToService {
        loop {
            tokio::select! {
                Some(said) = self.said.recv() => match said {
                    ClusterSaid::Chat(line) if version >= CHATTING => {
                        return ToService::Chat { line };
                    }
                    ClusterSaid::Whisper(whisper) if version >= WHISPERS => {
                        return ToService::Whisper(whisper);
                    }
                    other => self.refuse(other),
                },
                Ok(()) = self.online.changed(), if version >= WHISPERS => {
                    let names = self.online.borrow_and_update().to_vec();
                    return ToService::Online { names };
                }
                else => std::future::pending().await,
            }
        }
    }

    /// Does `work`, during which there is no link: chat that comes late is
    /// worse than chat that does not come, and a private message is refused.
    pub(super) async fn unlinked<T>(&mut self, work: impl Future<Output = T>) -> T {
        tokio::pin!(work);
        loop {
            tokio::select! {
                done = &mut work => return done,
                Some(said) = self.said.recv() => self.refuse(said),
            }
        }
    }

    /// Tells the sender of a private message that nobody was found.
    fn refuse(&self, said: ClusterSaid) {
        if let ClusterSaid::Whisper(whisper) = said {
            let found = false;
            self.kernel
                .cluster(ClusterSaid::Whispered { whisper, found });
        }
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
        let said = match message {
            FromService::Shared { key, value } => return self.lists.entry(key, value),
            FromService::AllShared => return self.lists.all_sent(),
            FromService::Wanted { key } => return self.lists.wanted(&key),
            FromService::Answered { id, answer } => return self.calls.answered(id, answer).await,
            FromService::Written { .. } | FromService::Claimed { .. } => return,
            FromService::Chat { line } => ClusterSaid::Chat(line),
            FromService::Whisper(whisper) => ClusterSaid::Whisper(whisper),
            FromService::Whispered { whisper, found } => ClusterSaid::Whispered { whisper, found },
        };
        self.chat.kernel.cluster(said);
    }
}
