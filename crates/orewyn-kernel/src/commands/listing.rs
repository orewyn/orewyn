//! The commands that a source may run, for a plugin that shows them
//! (`host:commands/run.list`), such as one that provides `help`
//! ([ADR-3414](../../../../docs/adr/ADR-3414-a-plugin-takes-any-name.md)).

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};

use super::{Asked, Source};
use crate::kernel::tick::State;
use crate::model::command::{CommandSpec, usage};

/// The most lists that a plugin gets in a tick: each holds every command of the instance.
const MAX_LISTS: u32 = 64;

fn strings(all: impl IntoIterator<Item = String>) -> Tag {
    Tag::List(all.into_iter().map(Tag::String).collect())
}

fn command(spec: CommandSpec) -> Tag {
    let ways = spec.syntaxes.iter().map(|s| usage(s));
    Tag::Compound(Compound::from([
        ("ways".to_owned(), strings(ways)),
        ("name".to_owned(), Tag::String(spec.name)),
        ("aliases".to_owned(), strings(spec.aliases)),
        ("description".to_owned(), Tag::String(spec.description)),
    ]))
}

impl State {
    /// The answer to the `list` of `ask`.
    pub(super) fn list_commands(&mut self, by: &Source, ask: &Asked) -> Vec<u8> {
        let mut out = Compound::from([
            ("tag".to_owned(), Tag::Int(ask.tag.cast_signed())),
            ("console".to_owned(), Tag::Int(ask.console.cast_signed())),
        ]);
        let listed = self.asked.listed.entry(ask.plugin.clone()).or_default();
        if *listed < MAX_LISTS {
            *listed += 1;
            let commands = self.runnable(by.level, by.player.is_some());
            let commands = commands.into_iter().map(command).collect();
            out.insert("commands".to_owned(), Tag::List(commands));
        } else {
            let why = "Too many command lists in one tick".to_owned();
            out.insert("error".to_owned(), Tag::String(why));
        }
        nbt::write_unnamed(&out)
    }
}
