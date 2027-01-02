//! Resolving words that a plugin parses itself, such as the chain of `execute`, for a source.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};

use super::{Arg, Entity};
use crate::Rotation;
use crate::answer::Answer;
use crate::error::Error;
use crate::handles::PlayerHandle;

/// Who the host says sent the answer.
pub(crate) const SENDER: &str = "host:commands/resolve";

/// The bit that tells the tickets of [`Ctx::resolve`](crate::Ctx) from the numbers of the host.
const TICKET: u64 = 1 << 63;

/// Words to resolve, of the kind that a command argument of this name has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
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
    /// A function or a tag (`#acme:all`). It runs, as the source, as `execute if function`
    /// runs one, and the value says whether it passes: whether it returned other than 0.
    Function(&'a str),
}

/// The answer of [`Ctx::resolve`](crate::Ctx), for `#[orewyn::resolved]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    /// The ticket that the call returned, and one value for each of the words, in order:
    /// [`Arg::Entities`], [`Arg::Players`], [`Arg::Position`], [`Arg::Rotation`] or, for a
    /// function, [`Arg::Bool`]. An error
    /// says why the first word that failed did.
    pub answer: Answer<Vec<Arg>>,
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

pub(super) fn string(c: &Compound, key: &str) -> Option<String> {
    match c.get(key) {
        Some(Tag::String(v)) => Some(v.clone()),
        _ => None,
    }
}

fn rotation(value: &Tag) -> Option<Rotation> {
    let Tag::List(all) = value else { return None };
    match all.as_slice() {
        [Tag::Float(yaw), Tag::Float(pitch)] => Some([*yaw, *pitch].into()),
        _ => None,
    }
}

fn entity(value: &Tag) -> Option<Entity> {
    let Tag::Compound(c) = value else { return None };
    Some(Entity {
        uuid: string(c, "uuid")?.parse().ok()?,
        kind: string(c, "kind")?,
        position: (doubles(c.get("at")?)?).into(),
        world: string(c, "world")?,
        rotation: rotation(c.get("facing")?)?,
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
        "rotation" => Arg::Rotation(rotation(held)?),
        "bool" => match held {
            Tag::Byte(v) => Arg::Bool(*v != 0),
            _ => return None,
        },
        _ => return None,
    })
}

impl Resolved {
    /// Reads the bytes of the host's message.
    pub(crate) fn read(payload: &[u8]) -> Option<Self> {
        let c = nbt::read_unnamed(payload).ok()?;
        let number = |key| match c.get(key) {
            Some(Tag::Int(v)) => Some(v.cast_unsigned()),
            _ => None,
        };
        let result = match c.get("values") {
            Some(Tag::List(all)) => Ok(all.iter().map(value).collect::<Option<_>>()?),
            _ => Err(Error::from(string(&c, "error")?)),
        };
        Some(Self {
            answer: Answer::new(TICKET | u64::from(number("tag")?), result),
            console: number("console").filter(|c| *c != 0),
        })
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;
    use core::sync::atomic::{AtomicU32, Ordering};

    use super::{Resolved, TICKET, Words};
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::events::CommandSource;

    /// The number of the next call of this copy.
    static NEXT: AtomicU32 = AtomicU32::new(1);

    impl Ctx {
        /// Resolves words as a command of `source` would, after this call and before
        /// anything else goes on. `#[orewyn::resolved]` gets the values. A function runs
        /// then. A selector needs
        /// a level of 2, and the level is at most that. Needs `host:commands/run`. Over 128
        /// words, or words that match over 65,536 entities and players together, the
        /// answer is an error.
        ///
        /// # Errors
        ///
        /// The words are over 32 KiB or hold a line break, or the permission is missing.
        pub fn resolve(
            &mut self,
            source: &CommandSource,
            words: &[Words<'_>],
        ) -> Result<Ticket, Error> {
            self.resolve_for(source, words, 0)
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
        ) -> Result<Ticket, Error> {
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
                    Words::Function(t) => ("function", t),
                };
                if text.contains('\n') {
                    return Err(Error::new("a word holds no line break"));
                }
                for part in [kind, " ", text, "\n"] {
                    lines.push_str(part);
                }
            }
            let [sender, executor] = super::super::run::uuids(source);
            let tag = NEXT.fetch_add(1, Ordering::Relaxed);
            crate::world::host::commands::run::resolve(
                &lines,
                &sender,
                &executor,
                &source.world,
                &super::super::run::place(source),
                source.level,
                source.origin.0,
                console,
                tag,
            )?;
            Ok(Ticket(TICKET | u64::from(tag)))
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

        /// [`Ctx::resolve`] again, as part of the command that asked.
        ///
        /// # Errors
        ///
        /// As [`Ctx::resolve`].
        pub fn resolve(
            &self,
            ctx: &mut Ctx,
            source: &CommandSource,
            words: &[Words<'_>],
        ) -> Result<Ticket, Error> {
            ctx.resolve_for(source, words, self.console.unwrap_or(0))
        }

        /// [`Command::set_result`](super::super::Command::set_result) for the command that
        /// asked. Needs `host:display/write`.
        pub fn set_result(&self, ctx: &mut Ctx, value: i32) {
            if let Some(console) = self.console {
                // Fails only without the grant.
                let _ = ctx.command_result(console, value);
            }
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
        ) -> Result<Ticket, Error> {
            ctx.resolve_for(source, words, self.console.unwrap_or(0))
        }
    }
}
