//! The plugin type, its handlers and the dispatch table.
//!
//! `#[orewyn::plugin]` marks a struct as a plugin and `#[orewyn::handlers]`
//! marks the impl block that holds its handlers. The macros write the
//! traits of this module for the plugin; plugin code rarely names them.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! #[derive(Default)]
//! struct Quiet;
//!
//! impl Plugin for Quiet {
//!     const ID: &'static str = "acme:quiet";
//! }
//! impl Handlers for Quiet {}
//! impl StateHooks for Quiet {}
//! impl RegionHooks for Quiet {}
//! assert_eq!(Quiet::ID, "acme:quiet");
//! ```

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::convert::RawReaction;
use crate::events::{Decision, Raised, WorldEvent};
use crate::messages::Message;

/// A plugin: a type that the host makes once for each copy.
pub trait Plugin: Default + 'static {
    /// The plugin ID, the `id` of its `[[plugin]]` table in `orewyn.toml`.
    const ID: &'static str;
}

/// What a plugin does with each call. Every method has a default that does
/// nothing; `#[orewyn::handlers]` writes the ones that the plugin has.
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no handlers block",
    label = "add `#[orewyn::handlers]` to an impl block of this plugin (it can be empty)"
)]
pub trait Handlers {
    /// Called once for each copy, after the scope is known.
    ///
    /// # Errors
    ///
    /// An error stops the copy from starting.
    fn start(&mut self, _ctx: &mut Ctx) -> Result<(), Error> {
        Ok(())
    }

    /// Decides on one event. `None` means that no handler of this plugin is
    /// for that event.
    fn decide(&mut self, _ctx: &mut Ctx, _event: &Raised) -> Option<Vec<Decision>> {
        None
    }

    /// Reacts to the result of an event that was not cancelled.
    fn react(&mut self, _ctx: &mut Ctx, _reaction: &RawReaction) {}

    /// A player entered a world or left it.
    fn world_event(&mut self, _ctx: &mut Ctx, _event: &WorldEvent) {}

    /// A random tick picked a block whose random ticks the plugin claims
    /// (`[plugin.blocks]`, `#[orewyn::random_tick]`). Needs the `block-plugin` world.
    #[cfg(orewyn_blocks)]
    fn random_tick(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) {
    }

    /// A message from another copy arrived.
    fn message(&mut self, _ctx: &mut Ctx, _message: &Message) {}

    /// A timer of this copy is due ([`crate::schedule`], `#[orewyn::timer]`).
    fn timer(&mut self, _ctx: &mut Ctx, _name: &str) {}

    /// The database answered a request of this copy.
    fn database(&mut self, _ctx: &mut Ctx, _reply: &crate::db::Reply) {}

    /// Paths that this copy asked for were found.
    fn pathed(&mut self, _ctx: &mut Ctx, _reply: &crate::paths::Pathed) {}

    /// What mobs see, which [`Ctx::sense`] asked for (`#[orewyn::sensed]`).
    fn sensed(&mut self, _ctx: &mut Ctx, _reply: &crate::sensors::Sensing) {}

    /// A structure search of this copy ended.
    fn located(&mut self, _ctx: &mut Ctx, _reply: &crate::structures::Located) {}

    /// The picture of a render of this copy ([`crate::images`]).
    fn rendered(&mut self, _ctx: &mut Ctx, _reply: &crate::images::Rendered) {}
    /// Computes the result of a job, in a copy of its own ([`crate::jobs`], `#[orewyn::job]`).
    ///
    /// # Errors
    ///
    /// Why there is no result; the plugin that started the job reads it.
    fn job(&mut self, _ctx: &mut Ctx, _input: &[u8]) -> Result<Vec<u8>, Error> {
        Err(Error::new("the plugin has no job handler"))
    }

    /// A job of this copy ended (`#[orewyn::job_done]`).
    fn job_done(&mut self, _ctx: &mut Ctx, _done: &crate::jobs::Done) {}

    /// The answer of a cluster call of this copy (`#[orewyn::cluster_done]`,
    /// [`crate::cluster`]).
    fn cluster_done(&mut self, _ctx: &mut Ctx, _answer: &crate::cluster::Answer) {}

    /// The answer of a profile lookup of this copy ([`crate::profiles`]).
    fn profiled(&mut self, _ctx: &mut Ctx, _reply: &crate::profiles::Profiled) {}

    /// A file of the plugin's folder changed ([`crate::settings`]).
    fn settings_changed(&mut self, _ctx: &mut Ctx, _changed: &crate::settings::SettingsChanged) {}

    /// The answer of an HTTP request of this copy ([`crate::http`]).
    fn http_reply(&mut self, _ctx: &mut Ctx, _reply: &crate::http::Reply) {}

    /// An HTTP request for this plugin.
    fn http(&mut self, _ctx: &mut Ctx, _request: &crate::http::Incoming) {}

    /// The chunks of [`crate::Ctx::fetch_chunks`] can be read, during this tick only.
    fn fetched(&mut self, _ctx: &mut Ctx, _reply: &crate::blocks::Fetched) {}

    /// Runs once for each tick that has no decide work: the place for systems
    /// that read queries and write columns. The host ticks a copy only if its
    /// manifest has a query, or a message or a due timer waits for it.
    fn tick(&mut self, _ctx: &mut Ctx) {}
}
