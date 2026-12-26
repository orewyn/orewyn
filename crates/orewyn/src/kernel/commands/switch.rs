//! `instance`: the proxy moves players to another game instance
//! ([ADR-0294](../../../../../docs/adr/ADR-0294-switching-instances.md)).

use crate::model::command::Invocation;
use crate::model::{PlayerCommand, Travel};

use super::Source;
use crate::kernel::tick::State;

pub(super) fn switch(st: &mut State, by: &Source, i: &Invocation) {
    let name = i.arg("name");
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
        let instance = name.to_owned();
        st.send_command(p, PlayerCommand::Travel(Travel::Switch { instance }));
    }
    // The proxy knows the instances, so it tells each player how it went.
    st.say_to(by, &format!("Asked the proxy to move {who} to {name}"));
}
