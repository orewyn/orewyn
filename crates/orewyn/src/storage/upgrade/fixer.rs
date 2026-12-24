//! What one `DataVersion` step changes. The walk over a chunk is shared
//! ([`crate::storage::upgrade::run`]), so a step only says what it does to one thing.

use crate::protocol::NbtCompound;

/// A change to one compound.
pub type Apply = fn(&mut NbtCompound) -> Result<(), FixError>;

/// One `DataVersion` step. Every hook is optional.
#[derive(Debug, Clone, Copy)]
pub struct Fixer {
    /// Data written by an older `DataVersion` than this one needs the step.
    pub version: i32,
    /// What the step does, for errors.
    pub name: &'static str,
    /// The chunk root.
    pub chunk: Option<Apply>,
    /// The root of `level.dat`.
    pub level: Option<Apply>,
    /// Each block entity, in a chunk or on its own.
    pub block_entity: Option<Apply>,
    /// Each item stack, also the ones inside other items.
    pub item: Option<Apply>,
    /// Each entity: passengers and the ones in spawners, beehives and items too.
    pub entity: Option<Apply>,
}

impl Fixer {
    /// A step with no hooks, to extend with struct update syntax.
    #[must_use]
    pub const fn new(version: i32, name: &'static str) -> Self {
        Self {
            version,
            name,
            chunk: None,
            level: None,
            block_entity: None,
            item: None,
            entity: None,
        }
    }
}

/// Why a step failed. [`crate::storage::upgrade::run`] adds the step.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("key `{key}`: {reason}")]
pub struct FixError {
    /// The NBT key that the step could not read.
    pub key: String,
    /// What is wrong with it.
    pub reason: String,
}

impl FixError {
    /// An error about `key`.
    pub fn new(key: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            reason: reason.into(),
        }
    }
}
