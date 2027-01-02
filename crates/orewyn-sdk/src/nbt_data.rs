//! The data of entities, players and command storage, by NBT path, as `/data` reads and
//! changes it (`host:nbt`). Reading needs `host:nbt/read` and changing `host:nbt/write`.
//!
//! A read is answered later, at `#[orewyn::data_read]`, with every value that the path
//! selects. None means that nothing matches, as `execute if data` asks. A change applies
//! after this tick's calls, in the order asked, and before a read that was asked after it. One
//! that cannot apply, such as for an entity that is gone, is logged and dropped.
//!
//! [`DataTarget::Player`] reaches a player who is away too, and needs permissions of its
//! own. A read of one who never was here answers why.
//!
//! A value that the plugin holds, such as the NBT of a block entity, takes the same paths at
//! once: [`Ctx::select_tag`](crate::ctx::Ctx::select_tag),
//! [`Ctx::write_tag`](crate::ctx::Ctx::write_tag) and
//! [`Ctx::show_tag`](crate::ctx::Ctx::show_tag). They need `host:registry/read`.
//!
//! ```
//! use orewyn::nbt_data::DataTarget;
//! use orewyn::prelude::*;
//!
//! fn mark(ctx: &mut Ctx, uuid: orewyn::Uuid) -> Result<(), Error> {
//!     let target = DataTarget::Entity(uuid);
//!     ctx.merge_data(target, "", "{Tags:['seen']}")?;
//!     ctx.fetch_data(target, "Pos[1]")?;
//!     Ok(())
//! }
//! # let _ = mark;
//! ```

use alloc::vec::Vec;

pub use orewyn_nbt::file::{Compound, Tag};
use orewyn_shared::nbt;

use crate::Uuid;
use crate::answer::Answer;
use crate::error::Error;

/// The sender of the answers.
pub(crate) const SENDER: &str = "host:nbt";

/// Whose data a call reads or changes.
// closed: vanilla's third source, a block, has calls of its own
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataTarget<'a> {
    /// The entity or online player with this UUID, as a selector gives it.
    Entity(Uuid),
    /// The command storage with this ID, such as `acme:arena`.
    Storage(&'a str),
    /// The saved data of the player with this UUID, online or not. It needs the
    /// permission `host:nbt/player-read` to read and `host:nbt/player-write` to change.
    Player(Uuid),
}

/// A change of a value that the plugin holds, as `/data modify`, `merge` and `remove` do.
// closed: the changes of vanilla's `/data`; `append` and `prepend` are `Insert` at -1 and 0
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TagEdit<'a> {
    /// Deep-merges a compound into every compound that the path selects.
    Merge(&'a Tag),
    /// Puts a value in every place that the path selects.
    Set(&'a Tag),
    /// Takes away what the path selects.
    Remove,
    /// Inserts a value into every list that the path selects, at an index that counts from
    /// the end if negative.
    Insert(i32, &'a Tag),
}

/// What a change did: how many tags it changed, or why the path does not fit the value,
/// which then is as it was.
// closed: what vanilla's `/data` tells apart
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edited {
    /// This many tags changed. 0 means that the value already was so.
    Changed(usize),
    /// Nothing is at the path: vanilla's "Found no elements matching".
    NothingFound,
    /// What the path selects is no compound: "Expected object".
    NotCompound,
    /// What the path selects is no list: "Expected list".
    NotList,
    /// The value has the wrong type for its place.
    WrongType,
    /// The index is outside the list: "Invalid list index".
    BadIndex,
}

/// The value that the instance packs as `{v: value}`.
fn value(bytes: &[u8]) -> Option<Tag> {
    nbt::read_unnamed(bytes).ok()?.remove("v")
}

/// The matches of an answer, or why there are none.
fn matches(bytes: &[u8]) -> Result<Vec<Tag>, Error> {
    let bad = || Error::new("the instance sent data that does not read");
    let (&status, rest) = bytes.split_first().ok_or_else(bad)?;
    if status != 0 {
        return Err(Error::new(alloc::string::String::from_utf8_lossy(rest)));
    }
    let (count, mut rest) = rest.split_first_chunk::<4>().ok_or_else(bad)?;
    (0..u32::from_le_bytes(*count))
        .map(|_| {
            let (length, after) = rest.split_first_chunk::<4>()?;
            let (one, after) = after.split_at_checked(u32::from_le_bytes(*length) as usize)?;
            rest = after;
            value(one)
        })
        .collect::<Option<_>>()
        .ok_or_else(bad)
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Answer<Vec<Tag>> {
    Answer::new(ticket, matches(bytes))
}

#[cfg(orewyn_worlds)]
mod calls;
