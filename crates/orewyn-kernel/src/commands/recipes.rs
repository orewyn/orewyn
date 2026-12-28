//! `recipe give` and `recipe take`, as vanilla's.

use std::sync::Arc;

use crate::model::command::Invocation;

use super::Source;
use crate::kernel::tick::State;

pub(super) fn recipe(st: &mut State, by: &Source, i: &Invocation) {
    // The first syntax is `give`.
    let give = i.syntax == 0;
    let data = Arc::clone(&st.inventories.data);
    let book = &data.recipes.book;
    let wanted = i.arg("recipe");
    let Some(names) = book.named(wanted) else {
        return st.reply(by, &format!("Unknown recipe '{wanted}'"));
    };
    for player in st.targets(by, i.arg("targets")) {
        let count = if give {
            st.award_recipes(player, names.iter().copied())
        } else {
            st.revoke_recipes(player, names.iter().copied())
        };
        let name = st.player_name(player);
        match (count, give) {
            (0, true) => st.reply(by, "No new recipes were learned"),
            (0, false) => st.reply(by, "No recipes could be forgotten"),
            (n, true) => st.success(by, &format!("Unlocked {n} recipe(s) for {name}")),
            (n, false) => st.success(by, &format!("Took {n} recipe(s) from {name}")),
        }
    }
}
