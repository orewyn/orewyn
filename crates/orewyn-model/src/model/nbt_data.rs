//! The data that `host:nbt` reads and changes: entities, players and command storage, as the
//! `/data` command of vanilla sees them.

use std::collections::BTreeMap;

use super::text::pretty;
pub use crate::wire::nbt::path::{NbtPath, PathError};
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
    /// Inserts a value into every list that the path selects, at an index.
    Insert(i32, Box<Nbt>),
}

/// The network NBT of the text component that vanilla shows for the value `v` of the
/// network NBT of `{v: value}`: its SNBT, coloured.
///
/// # Errors
///
/// The bytes hold no value, or one that nests too deeply to be shown.
pub fn shown(bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(encode_to_vec(&pretty(&value(bytes)?, true)?))
}

/// Why an action cannot run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The path does not fit the data.
    #[error(transparent)]
    Path(#[from] PathError),
    /// Anything else, such as data that is too large.
    #[error("{0}")]
    Other(String),
}

/// What a call did.
#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    /// The answer of a read: a `0`, the number of matches and each as a little-endian
    /// `u32` length and the network NBT of `{v: match}`.
    Answer(Vec<u8>),
    /// The data as it is now, and how many tags changed.
    Changed(Vec<u8>, usize),
    /// A change that changed nothing.
    Unchanged,
}

impl DataAction {
    /// [`DataAction::Merge`] of the compound `v` of the network NBT of `{v: value}`.
    ///
    /// # Errors
    ///
    /// The bytes hold no value, or one that is no compound.
    pub fn merge(bytes: &[u8]) -> Result<Self, String> {
        match value(bytes)? {
            Nbt::Compound(c) => Ok(Self::Merge(c)),
            _ => Err("`merge` takes a compound".to_owned()),
        }
    }

    /// [`DataAction::Insert`] of the value `v` of the network NBT of `{v: value}`.
    ///
    /// # Errors
    ///
    /// The bytes hold no value.
    pub fn insert(index: i32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::Insert(index, Box::new(value(bytes)?)))
    }

    /// [`DataAction::Set`] of the value `v` of the network NBT of `{v: value}`.
    ///
    /// # Errors
    ///
    /// The bytes hold no value.
    pub fn set(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::Set(Box::new(value(bytes)?)))
    }

    /// Runs the action at `path` of `data`, a compound of network NBT that is empty for none.
    /// Keys that only orewyn keeps are not seen, and neither they nor those in `fixed`
    /// change.
    ///
    /// # Errors
    ///
    /// The bytes are no compound, the path does not fit the data, or a change leaves more
    /// than [`MAX_DATA_BYTES`].
    pub fn apply(&self, path: &NbtPath, data: &[u8], fixed: &[&str]) -> Result<Applied, Refusal> {
        let data = compound(data).map_err(Refusal::Other)?;
        let mut seen = data.clone();
        for key in data.iter().map(|(k, _)| k).filter(|k| is_own(k)) {
            seen.remove(key);
        }
        // A value goes into every match: refuse before that many copies are made.
        let value = match self {
            Self::Merge(value) => encode_to_vec(value).len(),
            Self::Set(value) | Self::Insert(_, value) => {
                encode_to_vec(&NbtCompound::new().with("v", (**value).clone())).len()
            }
            Self::Get | Self::Remove => 0,
        };
        if value > 0 && path.get(&seen).len().saturating_mul(value) > MAX_DATA_BYTES {
            return Err(too_large());
        }
        let changed = match self {
            Self::Get => return Ok(Applied::Answer(answer(&path.get(&seen)))),
            Self::Merge(value) => path.merge(&mut seen, value),
            Self::Set(value) => path.set(&mut seen, value),
            Self::Remove => Ok(path.remove(&mut seen)),
            Self::Insert(index, value) => path.insert(&mut seen, *index, value),
        };
        let changed = changed?;
        if changed == 0 {
            return Ok(Applied::Unchanged);
        }
        for key in data.iter().map(|(k, _)| k).chain(fixed.iter().copied()) {
            if is_own(key) || fixed.contains(&key) {
                seen.remove(key);
                if let Some(kept) = data.get(key) {
                    seen.insert(key, kept.clone());
                }
            }
        }
        let new = encode_to_vec(&seen);
        if new.len() > MAX_DATA_BYTES {
            return Err(too_large());
        }
        Ok(Applied::Changed(new, changed))
    }
}

fn too_large() -> Refusal {
    Refusal::Other(format!("data holds at most {MAX_DATA_BYTES} bytes"))
}

/// Whether a key at the root is orewyn's own: what plugins stored, and what only orewyn keeps.
fn is_own(key: &str) -> bool {
    key == "orewyn" || key.starts_with("orewyn:")
}

fn answer(found: &[Nbt]) -> Vec<u8> {
    let mut out = vec![0];
    out.extend_from_slice(&len32(found.len()).to_le_bytes());
    for value in found {
        let one = encode_to_vec(&NbtCompound::new().with("v", value.clone()));
        out.extend_from_slice(&len32(one.len()).to_le_bytes());
        out.extend(one);
    }
    out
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

/// The compound `base` with each of `keys` as `over` has it.
///
/// # Errors
///
/// One of them is no compound.
pub fn overlay(base: &[u8], over: &[u8], keys: &[&str]) -> Result<Vec<u8>, String> {
    let mut out = compound(base)?;
    let over = compound(over)?;
    for &key in keys {
        if let Some(value) = over.get(key) {
            out.insert(key, value.clone());
        }
    }
    Ok(encode_to_vec(&out))
}

/// The compound `data` without `key`.
///
/// # Errors
///
/// The bytes are no compound.
pub fn without(data: &[u8], key: &str) -> Result<Vec<u8>, String> {
    let mut out = compound(data)?;
    out.remove(key);
    Ok(encode_to_vec(&out))
}

/// The value `v` of the network NBT of `{v: value}`, which is how a plugin passes one.
fn value(bytes: &[u8]) -> Result<Nbt, String> {
    let mut held = compound(bytes)?;
    held.remove("v").ok_or_else(|| "no value".to_owned())
}

/// The network NBT of a compound with nothing in it.
#[must_use]
pub fn empty_compound() -> Vec<u8> {
    encode_to_vec(&NbtCompound::new())
}

/// The namespace and path of the command storage that `id` names; the namespace is
/// `minecraft` without one. `None` for no ID. The namespace becomes a folder name, so it
/// is never dots alone.
#[must_use]
pub fn storage_id(id: &str) -> Option<(&str, &str)> {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.".contains(c);
    let fine = !namespace.chars().all(|c| c == '.')
        && namespace.chars().all(word)
        && !path.is_empty()
        && path.chars().all(|c| word(c) || c == '/');
    fine.then_some((namespace, path))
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
