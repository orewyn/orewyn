//! The data that `host:nbt` reads and changes: entities, players and command storage, as the
//! `/data` command of vanilla sees them.

use std::collections::BTreeMap;

use orewyn_shared::world::SavedEntity;

use crate::wire::nbt::path::NbtPath;
use crate::wire::{Decode, Nbt, NbtCompound, encode_to_vec};

/// The most bytes that one target may hold after a change.
pub const MAX_DATA_BYTES: usize = 2 * 1024 * 1024;

/// What a call does at a path.
#[derive(Debug, Clone, PartialEq)]
pub enum DataAction {
    /// Answers every value that the path selects.
    Get,
    /// Deep-merges a compound into every compound that the path selects.
    Merge(NbtCompound),
    /// Puts a value in every place that the path selects.
    Set(Box<Nbt>),
    /// Takes away what the path selects.
    Remove,
}

impl DataAction {
    /// The answer of [`DataAction::Get`]: a `0`, the number of matches and each as a
    /// little-endian `u32` length and the network NBT of `{v: match}`.
    #[must_use]
    pub fn answer(data: &NbtCompound, path: &NbtPath) -> Vec<u8> {
        let found = path.get(data);
        let mut out = vec![0];
        out.extend_from_slice(&len32(found.len()).to_le_bytes());
        for value in found {
            let one = encode_to_vec(&NbtCompound::new().with("v", value));
            out.extend_from_slice(&len32(one.len()).to_le_bytes());
            out.extend(one);
        }
        out
    }

    /// Changes `data` at `path`; returns whether anything changed.
    ///
    /// # Errors
    ///
    /// The path does not fit the data.
    pub fn change(&self, data: &mut NbtCompound, path: &NbtPath) -> Result<bool, String> {
        let changed = match self {
            Self::Get => Ok(0),
            Self::Merge(value) => path.merge(data, value),
            Self::Set(value) => path.set(data, value),
            Self::Remove => Ok(path.remove(data)),
        };
        changed.map(|n| n > 0).map_err(|e| e.to_string())
    }
}

/// A length on the wire; what is longer than `u32` is refused long before.
fn len32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// The compound of stored or network NBT bytes; an empty slice is an empty compound.
///
/// # Errors
///
/// The bytes are no compound.
pub fn compound(mut bytes: &[u8]) -> Result<NbtCompound, String> {
    if bytes.is_empty() {
        return Ok(NbtCompound::new());
    }
    NbtCompound::decode(&mut bytes).map_err(|e| e.to_string())
}

/// The value `v` of the network NBT of `{v: value}`, which is how a plugin passes one.
///
/// # Errors
///
/// The bytes are no compound with a `v`.
pub fn value(bytes: &[u8]) -> Result<Nbt, String> {
    let mut held = compound(bytes)?;
    held.remove("v").ok_or_else(|| "no value".to_owned())
}

/// An entity as its saved compound, and back.
pub trait EntityNbtFormat {
    /// The compound that a chunk would save, as network NBT.
    ///
    /// # Errors
    ///
    /// The stored data of the entity cannot be read.
    fn entity_nbt(&self, saved: &SavedEntity) -> Result<Vec<u8>, String>;

    /// The entity of such a compound; `None` when it lacks a type, a UUID or a position.
    fn entity_of_nbt(&self, nbt: &[u8]) -> Option<SavedEntity>;
}

/// Where command storage is kept: for each namespace, the network NBT of each ID's path.
pub trait CommandStore: core::fmt::Debug + Send + Sync {
    /// The storages of a namespace; empty when there are none.
    ///
    /// # Errors
    ///
    /// The data exists but cannot be read.
    fn load(&self, namespace: &str) -> Result<BTreeMap<String, Vec<u8>>, String>;

    /// Keeps the storages of a namespace.
    ///
    /// # Errors
    ///
    /// The data cannot be written.
    fn save(&self, namespace: &str, storages: &BTreeMap<String, Vec<u8>>) -> Result<(), String>;
}
