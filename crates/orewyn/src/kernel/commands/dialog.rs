//! `dialog`, for the dialogs of the vanilla data.

use crate::model::PlayerCommand;
use crate::model::command::Invocation;

use super::Source;
use crate::kernel::tick::State;

pub(super) fn dialog(st: &mut State, by: &Source, i: &Invocation) {
    let command = if i.syntax == 0 {
        let word = i.arg("dialog");
        let name = if word.contains(':') {
            word.to_owned()
        } else {
            format!("minecraft:{word}")
        };
        let found = st.commands.dialogs.iter().position(|d| *d == name);
        match found.and_then(|n| i32::try_from(n).ok()) {
            Some(id) => PlayerCommand::ShowRegistryDialog(id),
            None => return st.reply(by, &format!("Unknown dialog `{word}`")),
        }
    } else {
        PlayerCommand::CloseDialog(None)
    };
    for target in st.targets(by, i.arg("targets")) {
        let name = st.player_name(target);
        st.send_command(target, command.clone());
        let done = if i.syntax == 0 {
            format!("Displayed dialog to {name}")
        } else {
            format!("Cleared dialog for {name}")
        };
        st.say_to(by, &done);
    }
}
