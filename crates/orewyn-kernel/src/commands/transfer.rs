//! `transfer`, and `instance`: the proxy moves players to another game instance
//! ([ADR-0294](../../../../docs/adr/ADR-0294-switching-instances.md)).

use crate::model::command::Invocation;
use crate::model::{PlayerCommand, Travel};

use super::Source;
use crate::kernel::tick::State;

/// The port when none is given.
const PORT: u16 = 25_565;

/// Sends the players that `targets` names, by default the sender, on their way, and says how
/// a message names them.
fn send(st: &mut State, by: &Source, i: &Invocation, travel: &Travel) -> Option<String> {
    let word = Some(i.arg("targets")).filter(|t| !t.is_empty());
    if word.is_none() && by.executor.is_none() {
        st.reply(by, "A player is required to run this command here");
        return None;
    }
    let players = st.targets(by, word.unwrap_or("@s"));
    if players.is_empty() {
        return None;
    }
    let who = st.players_said(&players);
    for player in players {
        st.send_command(player, PlayerCommand::Travel(travel.clone()));
    }
    Some(who)
}

pub(super) fn transfer(st: &mut State, by: &Source, i: &Invocation) {
    let host = i.arg("hostname").to_owned();
    let port = i.arg("port").parse().unwrap_or(PORT);
    let said = format!("{host}:{port}");
    if let Some(who) = send(st, by, i, &Travel::Transfer { host, port }) {
        st.say_to(by, &format!("Transferring {who} to {said}"));
    }
}

pub(super) fn switch(st: &mut State, by: &Source, i: &Invocation) {
    let name = i.arg("name");
    let instance = name.to_owned();
    // The proxy knows the instances, so it tells each player how it went.
    if let Some(who) = send(st, by, i, &Travel::Switch { instance }) {
        st.say_to(by, &format!("Asked the proxy to move {who} to {name}"));
    }
}
