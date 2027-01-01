//! `transfer`: sends players to another address. The `instance` and `proxy-version`
//! commands are the proxy's, and a game instance only says so to its console
//! ([ADR-3424](../../../../docs/adr/ADR-3424-the-proxy-provides-the-instance-command.md)).

use crate::model::command::{Invocation, PROXY_COMMANDS};
use crate::model::{PlayerCommand, Travel};

use super::{Connections, Source};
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

impl State {
    /// Runs a line of a console. A game instance without a command of this
    /// name says who has the proxy's.
    pub(super) fn run_unless_proxys(&mut self, console: &Source, line: &str) {
        let name = line.strip_prefix('/').unwrap_or(line).split(' ').next();
        let proxys = PROXY_COMMANDS.into_iter().find(|proxys| {
            self.commands.connections == Connections::Proxy && name == Some(*proxys)
        });
        match proxys {
            Some(name) if self.parse_command(console, line).is_err() => {
                self.reply(console, &format!("The proxy has /{name}"));
            }
            // Why it did not run is part of what it said.
            _ => {
                let _ = self.run_from(console, line);
            }
        }
    }
}
