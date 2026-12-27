//! Resolving words that a plugin parses itself, such as the chain of `execute`, for a source.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag, binary};

use super::{Arg, Entity};
use crate::handles::PlayerHandle;

/// Who the host says sent the answer.
pub(crate) const SENDER: &str = "host:commands/resolve";

/// Words to resolve, of the kind that a command argument of this name has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words<'a> {
    /// A name, a UUID or a selector of one entity.
    Entity(&'a str),
    /// A name, a UUID or a selector of entities.
    Entities(&'a str),
    /// A name or a selector of one player.
    Player(&'a str),
    /// A name or a selector of players.
    Players(&'a str),
    /// Three coordinates, `~` or `^`.
    Position(&'a str),
    /// Three coordinates of a block.
    BlockPos(&'a str),
    /// Yaw and pitch.
    Rotation(&'a str),
}

/// The answer of [`Ctx::resolve`](crate::Ctx), for `#[orewyn::resolved]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    /// The number that the plugin gave.
    pub tag: u32,
    /// One value for each of the words, in order: [`Arg::Entities`], [`Arg::Players`],
    /// [`Arg::Position`] or [`Arg::Rotation`]. An error says why the first word that failed did.
    pub result: Result<Vec<Arg>, String>,
    /// The waiting command that the words were part of.
    pub console: Option<u32>,
}

fn handle(value: &Tag) -> Option<PlayerHandle> {
    match value {
        Tag::IntArray(v) => match v.as_slice() {
            [slot, generation] => Some(PlayerHandle::new(
                slot.cast_unsigned(),
                generation.cast_unsigned(),
            )),
            _ => None,
        },
        _ => None,
    }
}

fn doubles<const N: usize>(value: &Tag) -> Option<[f64; N]> {
    let Tag::List(all) = value else { return None };
    let all = all.iter().map(|v| match v {
        Tag::Double(v) => Some(*v),
        _ => None,
    });
    all.collect::<Option<Vec<_>>>()?.try_into().ok()
}

fn string(c: &Compound, key: &str) -> Option<String> {
    match c.get(key) {
        Some(Tag::String(v)) => Some(v.clone()),
        _ => None,
    }
}

fn entity(value: &Tag) -> Option<Entity> {
    let Tag::Compound(c) = value else { return None };
    Some(Entity {
        uuid: string(c, "uuid")?,
        kind: string(c, "kind")?,
        position: (doubles(c.get("at")?)?).into(),
        player: c.get("player").and_then(handle),
    })
}

fn value(value: &Tag) -> Option<Arg> {
    let Tag::Compound(c) = value else { return None };
    let (name, held) = c.iter().next()?;
    let all = |held: &Tag| match held {
        Tag::List(all) => Some(all.clone()),
        _ => None,
    };
    Some(match name.as_str() {
        "entities" => Arg::Entities(all(held)?.iter().map(entity).collect::<Option<_>>()?),
        "players" => Arg::Players(all(held)?.iter().map(handle).collect::<Option<_>>()?),
        "position" => Arg::Position((doubles(held)?).into()),
        "rotation" => match all(held)?.as_slice() {
            [Tag::Float(yaw), Tag::Float(pitch)] => Arg::Rotation(([*yaw, *pitch]).into()),
            _ => return None,
        },
        _ => return None,
    })
}

impl Resolved {
    /// Reads the bytes of the host's message.
    pub(crate) fn read(payload: &[u8]) -> Option<Self> {
        let c = binary::read(payload).ok()?;
        let number = |key| match c.get(key) {
            Some(Tag::Int(v)) => Some(v.cast_unsigned()),
            _ => None,
        };
        let result = match c.get("values") {
            Some(Tag::List(all)) => Ok(all.iter().map(value).collect::<Option<_>>()?),
            _ => Err(string(&c, "error")?),
        };
        Some(Self {
            tag: number("tag")?,
            result,
            console: number("console").filter(|c| *c != 0),
        })
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;

    use super::{Resolved, Words};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::events::CommandSource;

    impl Ctx {
        /// Resolves words as a command of `source` would, after this call and before
        /// anything else goes on. `#[orewyn::resolved]` gets the values. A selector needs
        /// a level of 2, and the level is at most that. Needs `host:commands/run`. Over 128
        /// words, or words that match over 65,536 entities and players together, the
        /// [`Resolved::result`] is an error.
        ///
        /// # Errors
        ///
        /// The words are over 32 KiB or hold a line break, or the permission is missing.
        pub fn resolve(
            &mut self,
            source: &CommandSource,
            words: &[Words<'_>],
            tag: u32,
        ) -> Result<(), Error> {
            self.resolve_for(source, words, 0, tag)
        }

        #[allow(
            clippy::unused_self,
            reason = "a call to the host goes through the context"
        )]
        fn resolve_for(
            &mut self,
            source: &CommandSource,
            words: &[Words<'_>],
            console: u32,
            tag: u32,
        ) -> Result<(), Error> {
            let mut lines = String::new();
            for word in words {
                let (kind, text) = match word {
                    Words::Entity(t) => ("entity", t),
                    Words::Entities(t) => ("entities", t),
                    Words::Player(t) => ("player", t),
                    Words::Players(t) => ("players", t),
                    Words::Position(t) => ("position", t),
                    Words::BlockPos(t) => ("block_pos", t),
                    Words::Rotation(t) => ("rotation", t),
                };
                if text.contains('\n') {
                    return Err(Error::new("a word holds no line break"));
                }
                for part in [kind, " ", text, "\n"] {
                    lines.push_str(part);
                }
            }
            let [sender, executor] = super::super::run::uuids(source);
            Ok(crate::world::host::commands::run::resolve(
                &lines,
                &sender,
                &executor,
                &source.world,
                &super::super::run::place(source),
                source.level,
                console,
                tag,
            )?)
        }
    }

    impl Resolved {
        /// Runs `line` as `source` says, as part of the command that asked: what it says
        /// goes where that command's does. `tag` is as of [`Ctx::run_command`].
        ///
        /// # Errors
        ///
        /// As [`Ctx::run_command`].
        pub fn run(
            &self,
            ctx: &mut Ctx,
            source: &CommandSource,
            line: &str,
            tag: u32,
        ) -> Result<(), Error> {
            ctx.run_line(source, line, self.console.unwrap_or(0), tag)
        }
    }

    impl super::super::Command<'_> {
        /// [`Ctx::resolve`] as part of this command, so that [`Resolved::run`] answers
        /// where this command does.
        ///
        /// # Errors
        ///
        /// As [`Ctx::resolve`].
        pub fn resolve(
            &self,
            ctx: &mut Ctx,
            source: &CommandSource,
            words: &[Words<'_>],
            tag: u32,
        ) -> Result<(), Error> {
            ctx.resolve_for(source, words, self.console.unwrap_or(0), tag)
        }
    }
}
