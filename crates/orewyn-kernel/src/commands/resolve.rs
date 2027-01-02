//! The words that a plugin parses itself and asks the instance to resolve for a source
//! (`host:commands/run.resolve`): selectors, positions and rotations
//! ([ADR-0598](../../../../docs/adr/ADR-0598-a-plugin-resolves-words-of-its-own.md)).

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};

use super::{Asked, Source};
use crate::kernel::events::wire::{CommandEntity, CommandValue};
use crate::kernel::tick::State;
use crate::model::command::ArgKind;
use orewyn_contracts::contracts::Handle;

/// The most words of one request.
const MAX_WORDS: usize = 128;
/// The most entities and players in one answer, over all its words.
const MAX_FOUND: usize = 1 << 16;

fn kind(name: &str) -> Option<ArgKind> {
    Some(match name {
        "entity" => ArgKind::Entity,
        "entities" => ArgKind::Entities,
        "player" => ArgKind::Player,
        "players" => ArgKind::Players,
        "position" => ArgKind::Position,
        "block_pos" => ArgKind::BlockPos,
        "rotation" => ArgKind::Rotation,
        _ => return None,
    })
}

fn list(values: impl IntoIterator<Item = Tag>) -> Tag {
    Tag::List(values.into_iter().collect())
}

fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
    Tag::Compound(entries.map(|(k, v)| (k.to_owned(), v)).into())
}

fn handle(h: Handle) -> Tag {
    Tag::IntArray(vec![h.slot.cast_signed(), h.generation.cast_signed()])
}

fn entity(e: CommandEntity) -> Tag {
    let mut out = Compound::from([
        ("uuid".to_owned(), Tag::String(e.uuid)),
        ("kind".to_owned(), Tag::String(e.kind)),
        ("at".to_owned(), list(e.position.map(Tag::Double))),
        ("world".to_owned(), Tag::String(e.world)),
        ("facing".to_owned(), list(e.rotation.map(Tag::Float))),
    ]);
    if let Some(player) = e.player {
        out.insert("player".to_owned(), handle(player));
    }
    Tag::Compound(out)
}

fn value(value: CommandValue) -> Option<Tag> {
    Some(match value {
        CommandValue::Entities(all) => compound([("entities", list(all.into_iter().map(entity)))]),
        CommandValue::Players(all) => compound([("players", list(all.into_iter().map(handle)))]),
        CommandValue::Position(p) => compound([("position", list(p.map(Tag::Double)))]),
        CommandValue::Rotation(r) => compound([("rotation", list(r.map(Tag::Float)))]),
        CommandValue::Bool(b) => compound([("bool", Tag::Byte(b.into()))]),
        _ => return None,
    })
}

impl State {
    /// One `kind text` line resolved.
    fn resolve_line(&mut self, by: &Source, line: &str) -> Result<CommandValue, String> {
        let (name, text) = line.split_once(' ').unwrap_or((line, ""));
        if name == "function" {
            return self.function_check(by, text).map(CommandValue::Bool);
        }
        let kind = kind(name).ok_or_else(|| format!("No words of the kind {name}"))?;
        self.value(by, &kind, text)
    }

    /// The values of the lines, up to [`MAX_WORDS`] lines and [`MAX_FOUND`] matches, so
    /// that a short request cannot build a huge answer in host memory.
    fn resolve_lines(&mut self, by: &Source, lines: &str) -> Result<Vec<Tag>, String> {
        if lines.lines().nth(MAX_WORDS).is_some() {
            return Err(format!("At most {MAX_WORDS} words are resolved at once"));
        }
        let mut found = 0;
        lines
            .lines()
            .map(|line| {
                let resolved = self.resolve_line(by, line)?;
                found += match &resolved {
                    CommandValue::Entities(all) => all.len(),
                    CommandValue::Players(all) => all.len(),
                    _ => 0,
                };
                if found > MAX_FOUND {
                    return Err(format!(
                        "The words match more than {MAX_FOUND} entities and players"
                    ));
                }
                let name = line.split_once(' ').map_or(line, |(name, _)| name);
                value(resolved).ok_or_else(|| format!("Cannot resolve {name}"))
            })
            .collect()
    }

    /// The answer to the words of `ask`: the values, or why the first that failed did.
    pub(super) fn resolve_words(&mut self, by: &Source, ask: &Asked) -> Vec<u8> {
        let values = self.resolve_lines(by, &ask.line);
        let mut out = Compound::from([
            ("tag".to_owned(), Tag::Int(ask.tag.cast_signed())),
            ("console".to_owned(), Tag::Int(ask.console.cast_signed())),
        ]);
        match values {
            Ok(values) => out.insert("values".to_owned(), list(values)),
            Err(why) => out.insert("error".to_owned(), Tag::String(why)),
        };
        nbt::write_unnamed(&out)
    }
}
