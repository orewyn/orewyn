//! The answers of [`crate::Ctx::bone_meal`] and [`crate::Ctx::grow_tree`].

use crate::answer::Answer;
use crate::error::Error;

pub(crate) const GROWN: &str = "host:blocks/grown";

/// The result is whether the block took the bone meal, or whether a tree grew.
pub(crate) fn grown(ticket: u64, bytes: &[u8]) -> Answer<bool> {
    let result = match bytes {
        [grew @ (0 | 1)] => Ok(*grew == 1),
        _ => Err(Error::new("the answer of the growth is not valid")),
    };
    Answer::new(ticket, result)
}
