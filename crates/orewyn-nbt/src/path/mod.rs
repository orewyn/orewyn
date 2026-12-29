//! Vanilla's NBT paths: `a.b[0]{c:1}`, as the `/data` command takes them.

mod insert;
mod node;
mod parse;
mod read;
mod remove;
mod seq;
#[cfg(test)]
mod tests;
mod walk;
mod write;

use alloc::vec::Vec;

use node::Node;

use super::MAX_DEPTH;

/// A parsed path. The empty path selects the root compound.
#[derive(Debug, Clone, PartialEq)]
pub struct NbtPath {
    nodes: Vec<Node>,
}

/// Why a path cannot be read or used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(transparent)]
pub struct PathError(#[from] Reason);

impl PathError {
    /// The number that `host:nbt/path` answers with for what vanilla says about it.
    #[must_use]
    pub const fn code(&self) -> u8 {
        match self.0 {
            Reason::NothingFound => 1,
            Reason::NotCompound => 2,
            Reason::NotList => 3,
            Reason::BadIndex => 5,
            Reason::Mismatch | Reason::Syntax(_) | Reason::TooDeep => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
enum Reason {
    #[error("Invalid NBT path at position {0}")]
    Syntax(usize),
    #[error("NBT path or data nests deeper than {MAX_DEPTH}")]
    TooDeep,
    #[error("Found no elements matching the path")]
    NothingFound,
    #[error("Expected a compound tag")]
    NotCompound,
    #[error("The value has the wrong type for its place")]
    Mismatch,
    #[error("Expected a list")]
    NotList,
    #[error("Invalid list index")]
    BadIndex,
}
