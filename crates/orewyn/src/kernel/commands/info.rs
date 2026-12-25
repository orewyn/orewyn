//! `help`, `list` and `seed`.

use crate::model::command::{Invocation, usage};

use super::Source;
use crate::kernel::tick::State;

pub(super) fn help(st: &mut State, by: &Source, i: &Invocation) {
    let only = i.arg("command");
    let lines: Vec<String> = st
        .specs(by.level)
        .iter()
        .filter(|s| only.is_empty() || s.is_called(only))
        .flat_map(|s| {
            s.syntaxes
                .iter()
                .map(|syntax| {
                    format!("/{} {}", s.name, usage(syntax))
                        .trim_end()
                        .to_owned()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    if lines.is_empty() {
        st.reply(by, "Unknown command");
        return;
    }
    st.answer(by, &lines.join("\n"));
}

pub(super) fn list(st: &mut State, by: &Source, _: &Invocation) {
    let names = st.online_names(by.player);
    let message = format!(
        "There are {} of a max of {} players online: {}",
        names.len(),
        st.max_players(),
        names.join(", ")
    );
    st.result(names.len());
    st.answer(by, &message);
}

pub(super) fn seed(st: &mut State, by: &Source, _: &Invocation) {
    let world = by.world.clone();
    let message = st.commands.seeds.get(&world).map_or_else(
        || format!("The world {world} has no seed"),
        |seed| format!("Seed: [{seed}]"),
    );
    st.answer(by, &message);
}
