//! `say`, `me` and `msg`.

use crate::model::command::Invocation;
use crate::model::{PlayerCommand, Text};

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

fn everyone(st: &mut State, line: String) {
    let all: Vec<EntityId> = st.players.values().copied().collect();
    st.deliver_chat(&all, &Text::plain(line));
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
    for target in st.targets(by, i.arg("target")) {
        let to = st.player_name(target);
        let line = Text::plain(format!("{from} whispers to you: {message}"));
        st.send_command(target, PlayerCommand::Message(line));
        st.answer(by, &format!("You whisper to {to}: {message}"));
    }
}
