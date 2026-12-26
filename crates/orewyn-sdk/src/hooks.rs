//! Hooks: how a plugin keeps its memory state across a reload and a trap.
//!
//! Each hook is a method of a trait with a default that does nothing. A
//! plugin marks the methods that it writes inside its `#[orewyn::handlers]`
//! block with `#[orewyn::save]` and `#[orewyn::restore]`; the macro implements
//! the trait.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! #[derive(Default)]
//! struct Counter { total: u32 }
//!
//! impl StateHooks for Counter {
//!     fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error> {
//!         Ok(vec![StateEntry::instance(self.total.to_le_bytes().to_vec())])
//!     }
//! }
//! # let _ = Counter::default();
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;

/// Who owns a saved entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateKey {
    /// The whole instance.
    Instance,
    /// One world.
    World(String),
    /// One section (8 by 8 chunks) of a world.
    Section {
        /// The world.
        world: String,
        /// Section x.
        x: i32,
        /// Section z.
        z: i32,
    },
}

/// One entry of saved state: a key and the plugin's own bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateEntry {
    /// The owner.
    pub key: StateKey,
    /// The bytes.
    pub bytes: Vec<u8>,
}

impl StateEntry {
    /// An entry that belongs to the instance.
    #[must_use]
    pub const fn instance(bytes: Vec<u8>) -> Self {
        Self {
            key: StateKey::Instance,
            bytes,
        }
    }

    /// An entry that belongs to a world.
    #[must_use]
    pub fn world(world: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            key: StateKey::World(world.into()),
            bytes,
        }
    }
}

/// Save and restore, for hot reload and for the restore after a trap. The
/// host calls `save` between two ticks and `restore` on the new copy after
/// `start`. The default saves nothing: the new copy starts empty.
pub trait StateHooks {
    /// Returns the state to keep.
    ///
    /// # Errors
    ///
    /// An error makes the host keep the previous save.
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error> {
        Ok(Vec::new())
    }

    /// Takes the state that `save` returned. `from_version` is the version of
    /// the plugin that saved, so new code can read an old format.
    ///
    /// # Errors
    ///
    /// An error makes the host roll the reload back.
    fn restore(
        &mut self,
        _ctx: &mut Ctx,
        _from_version: &str,
        _entries: Vec<StateEntry>,
    ) -> Result<(), Error> {
        Ok(())
    }
}
