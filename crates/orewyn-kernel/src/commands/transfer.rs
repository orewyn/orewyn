//! `transfer`.

use crate::model::command::Invocation;
use crate::model::{PlayerCommand, Travel};

use super::Source;
use crate::kernel::tick::State;

/// The port when none is given.
const PORT: u16 = 25_565;

pub(super) fn transfer(st: &mut State, by: &Source, i: &Invocation) {
    let host = i.arg("hostname");
    let port = i.arg("port").parse().unwrap_or(PORT);
    let word = Some(i.arg("targets")).filter(|t| !t.is_empty());
    if word.is_none() && by.executor.is_none() {
        return st.reply(by, "A player is required to run this command here");
    }
    let players = st.targets(by, word.unwrap_or("@s"));
    let who = match players.as_slice() {
        [] => return,
        [one] => st.player_name(*one),
        many => format!("{} players", many.len()),
    };
    for p in players {
        let host = host.to_owned();
        st.send_command(p, PlayerCommand::Travel(Travel::Transfer { host, port }));
    }
    st.say_to(by, &format!("Transferring {who} to {host}:{port}"));
}
