//! Vanilla's NBT paths: `a.b[0]{c:1}`, as the `/data` command takes them.

mod node;
mod parse;
mod read;
mod remove;
mod seq;
#[cfg(test)]
mod tests;
mod walk;
mod write;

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
}
