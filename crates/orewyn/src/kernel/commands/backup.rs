//! `backup`: copies the saved worlds, and lists the copies.

use crate::kernel::tick::State;
use crate::model::command::Invocation;

use super::Source;

pub(super) fn backup(st: &mut State, by: &Source, i: &Invocation) {
    let Some(store) = st.commands.backups.clone() else {
        return st.reply(by, "This instance makes no backups");
    };
    // `backup list`
    if i.syntax == 1 {
        return match store.list() {
            Ok(names) if names.is_empty() => st.answer(by, "There are no backups"),
            Ok(names) => st.answer(by, &format!("Backups: {}", names.join(", "))),
            Err(why) => st.reply(by, &format!("The backups cannot be read: {why}")),
        };
    }
    if store.worlds().is_empty() {
        return st.reply(by, "No world is saved, so there is nothing to back up");
    }
    if st.health.backups.busy() {
        return st.reply(by, "A backup runs already");
    }
    st.health.backups.ask(Some(by.clone()));
    st.answer(by, "Starting a backup");
}
