//! `help`, `list`, `seed` and `version`.

use crate::model::command::{ArgKind, Invocation, Part, usage};
use orewyn_model::version::{
    BUILD_TIME, DATA_PACK_FORMAT, DATA_VERSION, PROTOCOL_VERSION, RESOURCE_PACK_FORMAT,
    VERSION_NAME, VERSION_SERIES,
};

use super::Source;
use crate::kernel::tick::State;

/// Whether a syntax goes the way of the words typed after the command's name. Any word
/// stands for an argument that is not a choice.
fn leads(syntax: &[Part], path: &[&str]) -> bool {
    path.len() <= syntax.len()
        && syntax.iter().zip(path).all(|(part, word)| match part {
            Part::Literal(l) => l == word,
            Part::Arg {
                kind: ArgKind::Choice(c),
                ..
            } => c.iter().any(|c| c == word),
            Part::Arg { .. } => true,
        })
}

pub(super) fn help(st: &mut State, by: &Source, i: &Invocation) {
    let mut path = i.arg("command").split_whitespace();
    let only = path.next();
    let path: Vec<&str> = path.collect();
    let lines: Vec<String> = st
        .specs(by.level)
        .iter()
        .filter(|s| only.is_none_or(|name| s.is_called(name)))
        .flat_map(|s| {
            s.syntaxes
                .iter()
                .filter(|syntax| leads(syntax, &path))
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

pub(super) fn list(st: &mut State, by: &Source, i: &Invocation) {
    // `list uuids` is the second syntax.
    let names = if i.syntax == 0 {
        st.online_names(by.player)
    } else {
        st.online_names_and_ids(by.player)
    };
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

/// Vanilla's lines. The instance serves one release, whose ID is its name and which is
/// stable. No feedback rule hides them, as vanilla's are system messages.
pub(super) fn version(st: &mut State, by: &Source, _: &Invocation) {
    let (data, data_minor) = DATA_PACK_FORMAT;
    let (resource, resource_minor) = RESOURCE_PACK_FORMAT;
    let lines = [
        "Server version info:".to_owned(),
        format!("id = {VERSION_NAME}"),
        format!("name = {VERSION_NAME}"),
        format!("data = {DATA_VERSION}"),
        format!("series = {VERSION_SERIES}"),
        format!("protocol = {PROTOCOL_VERSION} (0x{PROTOCOL_VERSION:x})"),
        format!("build_time = {BUILD_TIME}"),
        format!("pack_resource = {resource}.{resource_minor}"),
        format!("pack_data = {data}.{data_minor}"),
        "stable = yes".to_owned(),
    ];
    st.functions.outcome.get_or_insert(1);
    for line in lines {
        st.say_to(by, &line);
    }
}
