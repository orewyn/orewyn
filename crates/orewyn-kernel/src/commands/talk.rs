//! `say`, `me` and `msg`.

use crate::model::command::Invocation;
use crate::model::{ChatKind, ChatLine, ClusterSaid, CommandMessage, PlayerCommand, Text, Whisper};

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::ArgKind;

impl State {
    /// The line of a message of a command, signed when the sender's client
    /// signed this text in the line that runs.
    fn command_message(&self, by: &Source, command: CommandMessage) -> ChatLine {
        let sender = by.player.and_then(|p| self.uuid_of(p));
        let said = sender.zip(self.actions.saying.as_deref().cloned());
        ChatLine::of_command(command, said)
    }
}

fn everyone(st: &mut State, by: &Source, kind: ChatKind, content: &str) {
    let command = CommandMessage {
        kind,
        name: Text::plain(st.source_name(by)),
        target: None,
        content: content.to_owned(),
    };
    let line = st.command_message(by, command);
    let all: Vec<EntityId> = st.players.values().copied().collect();
    st.deliver_chat(&all, &line);
}

pub(super) fn say(st: &mut State, by: &Source, i: &Invocation) {
    everyone(st, by, ChatKind::Say, i.arg("message"));
}

pub(super) fn me(st: &mut State, by: &Source, i: &Invocation) {
    everyone(st, by, ChatKind::Emote, i.arg("action"));
}

pub(super) fn msg(st: &mut State, by: &Source, i: &Invocation) {
    let message = i.arg("message");
    let from = st.source_name(by);
    if whisper_elsewhere(st, by, &from, i.arg("target"), message) {
        return;
    }
    for target in st.targets(by, i.arg("target")) {
        let to = st.player_name(target);
        let incoming = CommandMessage {
            kind: ChatKind::MessageIncoming,
            name: Text::plain(from.clone()),
            target: None,
            content: message.to_owned(),
        };
        let line = st.command_message(by, incoming.clone());
        st.send_command(target, PlayerCommand::Chat(Box::new(line)));
        // A player reads the message as their client's chat; anyone else
        // gets the answer of a command.
        let Some(sender) = by.player else {
            st.answer(by, &format!("You whisper to {to}: {message}"));
            continue;
        };
        let outgoing = CommandMessage {
            kind: ChatKind::MessageOutgoing,
            target: Some(Text::plain(to)),
            ..incoming
        };
        let line = st.command_message(by, outgoing);
        st.send_command(sender, PlayerCommand::Chat(Box::new(line)));
    }
}

/// Sends a message for a name that no player here has to the cluster, whose
/// answer comes in a later tick. `false` if it stays here.
// ponytail: only players whisper across instances, as an answer that comes
// later cannot reach RCON; a selector names players of this instance.
fn whisper_elsewhere(st: &mut State, by: &Source, from: &str, to: &str, message: &str) -> bool {
    let (Some(player), Some(cluster)) = (by.player, &st.commands.cluster) else {
        return false;
    };
    let cluster = cluster.clone();
    let here = st.find(by, &ArgKind::Players, to);
    if to.starts_with('@') || !here.is_ok_and(|found| found.is_empty()) {
        return false;
    }
    let Some(sender) = st.uuid_of(player) else {
        return false;
    };
    let whisper = Whisper {
        sender,
        from: from.to_owned(),
        to: to.to_owned(),
        message: message.to_owned(),
    };
    cluster.try_send(ClusterSaid::Whisper(whisper)).is_ok()
}

impl State {
    /// Answers the `msg` that sent `whisper`, if its sender is still here.
    pub(crate) fn whispered(&mut self, whisper: &Whisper, found: bool) {
        let Some(&sender) = self.players.get(&whisper.sender) else {
            return;
        };
        let source = self.source(Some(sender));
        if found {
            let Whisper { to, message, .. } = whisper;
            self.answer(&source, &format!("You whisper to {to}: {message}"));
        } else {
            self.reply(&source, "No player was found");
        }
    }
}
