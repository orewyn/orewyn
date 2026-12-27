//! The cache that all copies of a plugin share (`host:cache/shared`). Needs the permission
//! `host:cache/use` and a world-aware plugin world.
//!
//! A world generator answers on one copy for each thread, and each copy has its own memory.
//! What one copy [`put`]s here, the others [`get`]. The cache is bounded, and a reload empties
//! it. Thus a value can be missing at any time. Compute it again then, and never let what the
//! plugin does depend on whether it was there. Put into the key everything that the value
//! depends on, such as the seed and the dimension.
//!
//! ```
//! use orewyn::cache;
//! use orewyn::prelude::*;
//!
//! fn heights(seed: i64, x: i32, z: i32) -> Result<Vec<u8>, Error> {
//!     let key = format!("heights:{seed}:{x}:{z}");
//!     cache::get_or_make(key.as_bytes(), || Ok(vec![64; 256]))
//! }
//! # let _ = heights;
//! ```

use alloc::vec::Vec;

use crate::error::Error;
use crate::world::host::cache::shared;

/// The value of `key`, if the cache has it.
///
/// # Errors
///
/// When the key is longer than 256 bytes.
pub fn get(key: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    shared::get(key).map_err(Error::new)
}

/// Claims `key`. `true`: compute the value and [`put`] it. `false`: the value is there, or
/// another copy computes it, so [`wait`] for it or do other work first. A claim ends when its
/// value is put, and at the latest when the call that made it ends.
///
/// # Errors
///
/// As [`get`].
pub fn claim(key: &[u8]) -> Result<bool, Error> {
    shared::claim(key).map_err(Error::new)
}

/// Waits for the value of a key that another copy claimed. `None`: nobody computes it,
/// waiting could never end, or it takes longer than this call can wait.
///
/// # Errors
///
/// As [`get`].
pub fn wait(key: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    shared::wait(key).map_err(Error::new)
}

/// Keeps `value` for `key` and ends the claim of the key.
///
/// # Errors
///
/// As [`get`].
pub fn put(key: &[u8], value: &[u8]) -> Result<(), Error> {
    shared::put(key, value).map_err(Error::new)
}

/// The value of `key`: from the cache, from the copy that computes it now, or else from
/// `make`, whose result is kept for the others. `make` can call this for other keys.
///
/// # Errors
///
/// What `make` returns, and as [`get`].
pub fn get_or_make<E: From<Error>>(
    key: &[u8],
    make: impl FnOnce() -> Result<Vec<u8>, E>,
) -> Result<Vec<u8>, E> {
    if let Some(value) = get(key)? {
        return Ok(value);
    }
    if !claim(key)?
        && let Some(value) = wait(key)?
    {
        return Ok(value);
    }
    let value = make()?;
    put(key, &value)?;
    Ok(value)
}
