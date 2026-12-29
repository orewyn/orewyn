//! What the kernel hears from the other game instances of its cluster: chat
//! and private messages ([ADR-0483](../../../docs/adr/ADR-0483-private-messages-across-instances.md)).

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ChatLine, ClusterSaid, Input, PlayerCommand, Text, Whisper};

impl State {
    /// Takes what came from the cluster, which goes no further.
    pub(crate) fn hear_cluster(&mut self, said: ClusterSaid) {
        match &said {
            ClusterSaid::Chat(line) => {
                let line = ChatLine {
                    line: line.clone(),
                    by: None,
                    command: None,
                };
                self.deliver_chat(&self.everyone(), &line);
            }
            ClusterSaid::Whisper(whisper) => self.hear_whisper(whisper),
            ClusterSaid::Whispered { whisper, found } => self.whispered(whisper, *found),
        }
        self.note(|| Input::Said(said));
    }

    fn hear_whisper(&mut self, whisper: &Whisper) {
        let named = |p: &EntityId| self.player_name(*p) == whisper.to;
        let target = self.players.values().copied().find(named);
        if let Some(target) = target {
            let line = whisper_line(&whisper.from, &whisper.message);
            self.send_command(target, PlayerCommand::Message(line));
        }
    }
}

/// What the player of a private message reads.
pub(crate) fn whisper_line(from: &str, message: &str) -> Text {
    Text::plain(format!("{from} whispers to you: {message}"))
}
