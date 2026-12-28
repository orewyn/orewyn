//! The data of entities, players and command storage, by NBT path, as `/data` reads and
//! changes it (`host:nbt`). Reading needs `host:nbt/read` and changing `host:nbt/write`.
//!
//! A read is answered later, at `#[orewyn::data_read]`, with every value that the path
//! selects. None means that nothing matches, as `execute if data` asks. A change applies
//! after this tick's calls, in the order asked, and before a read that was asked after it. One
//! that cannot apply, such as for an entity that is gone, is logged and dropped.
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

pub use orewyn_shared::world::tag::Tag;
use orewyn_shared::world::tag::binary;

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
}

/// The value that the instance packs as `{v: value}`.
fn value(bytes: &[u8]) -> Option<Tag> {
    binary::read(bytes).ok()?.remove("v")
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
