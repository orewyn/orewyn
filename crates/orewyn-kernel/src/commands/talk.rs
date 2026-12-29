//! `say`, `me` and `msg`.

use crate::model::command::Invocation;
use crate::model::{ChatLine, ClusterSaid, PlayerCommand, Text, Whisper};

use super::Source;
use crate::kernel::cluster::whisper_line;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::ArgKind;

fn everyone(st: &mut State, line: String) {
    let all: Vec<EntityId> = st.players.values().copied().collect();
    let line = ChatLine {
        line: Text::plain(line),
        by: None,
    };
    st.deliver_chat(&all, &line);
}

pub(super) fn say(st: &mut State, by: &Source, i: &Invocation) {
    let line = format!("[{}] {}", st.source_name(by), i.arg("message"));
    everyone(st, line);
}

pub(super) fn me(st: &mut State, by: &Source, i: &Invocation) {
    let line = format!("* {} {}", st.source_name(by), i.arg("action"));
    everyone(st, line);
}

pub(super) fn msg(st: &mut State, by: &Source, i: &Invocation) {
    let message = i.arg("message");
    let from = st.source_name(by);
    if whisper_elsewhere(st, by, &from, i.arg("target"), message) {
        return;
    }
    for target in st.targets(by, i.arg("target")) {
        let to = st.player_name(target);
        let line = whisper_line(&from, message);
        st.send_command(target, PlayerCommand::Message(line));
        st.answer(by, &format!("You whisper to {to}: {message}"));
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
