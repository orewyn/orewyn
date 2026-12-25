//! `tag`: adds, removes and lists the tags of players and entities, with vanilla's messages.

use std::collections::BTreeSet;

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::{ArgKind, Invocation};

/// Whether Brigadier reads `tag` as one word.
fn is_word(tag: &str) -> bool {
    tag.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_-.+".contains(&b))
}

/// Adds or removes the tag on each, and says what changed.
fn change(st: &mut State, by: &Source, who: &[EntityId], tag: &str, add: bool) {
    if !is_word(tag) {
        let why = "Expected whitespace to end one argument, but found trailing data";
        return st.reply(by, why);
    }
    let tags = &mut st.entities.tags;
    let changed = who.iter().filter(|&&id| {
        if add {
            tags.add(id, tag)
        } else {
            tags.remove(id, tag)
        }
    });
    let changed = changed.count();
    if changed == 0 {
        let why = if add {
            "Target either already has the tag or has too many tags"
        } else {
            "Target does not have this tag"
        };
        return st.reply(by, why);
    }
    st.result(changed);
    let (did, to) = if add {
        ("Added", "to")
    } else {
        ("Removed", "from")
    };
    let whom = match who {
        [one] => st.entity_name(*one),
        many => format!("{} entities", many.len()),
    };
    st.success(by, &format!("{did} tag '{tag}' {to} {whom}"));
}

fn list(st: &mut State, by: &Source, who: &[EntityId]) {
    let all: BTreeSet<&str> = who
        .iter()
        .flat_map(|&id| st.entities.tags.of(id))
        .map(String::as_str)
        .collect();
    let count = all.len();
    let names = all.into_iter().collect::<Vec<_>>().join(", ");
    let message = match who {
        [one] if count == 0 => format!("{} has no tags", st.entity_name(*one)),
        [one] => format!("{} has {count} tag(s): {names}", st.entity_name(*one)),
        many if count == 0 => format!("There are no tags on the {} entities", many.len()),
        many => format!(
            "The {} entities have {count} total tag(s): {names}",
            many.len()
        ),
    };
    st.result(count);
    st.answer(by, &message);
}

pub(super) fn tag(st: &mut State, by: &Source, i: &Invocation) {
    let who = st.some_of(by, &ArgKind::Entities, i.arg("targets"));
    if who.is_empty() {
        return;
    }
    // The order of the syntaxes in the table.
    match i.syntax {
        0 => change(st, by, &who, i.arg("name"), true),
        1 => change(st, by, &who, i.arg("name"), false),
        _ => list(st, by, &who),
    }
}
