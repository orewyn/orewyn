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
//!     fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<u8>, Error> {
//!         Ok(self.total.to_le_bytes().to_vec())
//!     }
//! }
//! # let _ = Counter::default();
//! ```

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;

/// Save and restore, for hot reload and for the restore after a trap. The
/// host calls `save` between two ticks and `restore` on the new copy after
/// `start`. The default saves nothing: the new copy starts empty.
pub trait StateHooks {
    /// Returns the state to keep, in the plugin's own serialisation. An empty
    /// list means that there is no state.
    ///
    /// # Errors
    ///
    /// An error makes the host keep the previous save.
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<u8>, Error> {
        Ok(Vec::new())
    }

    /// Takes the state that `save` returned; the host does not call it for an
    /// empty one. `from_version` is the version of the plugin that saved, so
    /// new code can read an old format.
    ///
    /// # Errors
    ///
    /// An error makes the host roll the reload back.
    fn restore(
        &mut self,
        _ctx: &mut Ctx,
        _from_version: &str,
        _state: Vec<u8>,
    ) -> Result<(), Error> {
        Ok(())
    }
}
