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
mod calls;
