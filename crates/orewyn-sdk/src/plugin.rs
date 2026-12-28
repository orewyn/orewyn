//! The plugin type, its handlers and the dispatch table.
//!
//! `#[orewyn::plugin]` marks a struct as a plugin. `#[orewyn::handlers]` marks the impl block of
//! its handlers. The macros write these traits, and plugin code rarely names them.
//!
//! ```
//! # use orewyn::prelude::Plugin;
//! fn id<P: Plugin>() -> &'static str { P::ID }
//! ```

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::convert::RawReaction;
use crate::events::{Decision, Raised, WorldEvent};

mod id;
pub use id::Plugin;
mod stations;
pub use stations::StationHandlers;

/// What a plugin does with each call. Every method has a default that does nothing.
/// `#[orewyn::handlers]` writes the methods that the plugin has.
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no handlers block",
    label = "add `#[orewyn::handlers]` to an impl block of this plugin (it can be empty)"
)]
pub trait Handlers: StationHandlers {
    /// Whether the host calls the plugin every tick for [`Handlers::tick`].
    /// `#[orewyn::handlers]` sets it for a `#[orewyn::tick]` system. A plugin
    /// with queries is called every tick in any case.
    const TICKS: bool = false;

    /// Called once for each copy, before any other call.
    ///
    /// # Errors
    ///
    /// An error stops the copy from starting.
    fn start(&mut self, _ctx: &mut Ctx) -> Result<(), Error> {
        Ok(())
    }

    /// Decides on one event. `None`: no handler of this plugin is for that event.
    fn decide(&mut self, _ctx: &mut Ctx, _event: &Raised) -> Option<Vec<Decision>> {
        None
    }

    /// Reacts to the result of an event that was not cancelled.
    fn react(&mut self, _ctx: &mut Ctx, _reaction: &RawReaction) {}

    /// A player entered a world or left it.
    fn world_event(&mut self, _ctx: &mut Ctx, _event: &WorldEvent) {}

    /// A random tick of a claimed block (`#[orewyn::random_tick]`, `block-plugin` world).
    #[cfg(orewyn_blocks)]
    fn random_tick(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) {
    }

    /// A scheduled tick of a claimed block is due (`#[orewyn::scheduled_tick]`).
    #[cfg(orewyn_blocks)]
    fn scheduled_tick(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) {
    }

    /// A neighbour of a claimed block changed (`#[orewyn::neighbour_changed]`).
    #[cfg(orewyn_blocks)]
    fn neighbour_changed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) {
    }

    /// A claimed block is told to take its shape from a neighbour (`#[orewyn::shape_changed]`).
    #[cfg(orewyn_blocks)]
    fn shape_changed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) {
    }

    /// An entity is in a claimed block (`#[orewyn::entity_inside]`).
    #[cfg(orewyn_blocks)]
    fn entity_inside(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) {
    }

    /// A claimed block was set where `old` was (`#[orewyn::placed]`).
    #[cfg(orewyn_blocks)]
    fn placed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _old: crate::blocks::BlockState,
    ) {
    }

    /// A claimed block, `old`, is gone (`#[orewyn::removed]`).
    #[cfg(orewyn_blocks)]
    fn removed(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _old: crate::blocks::BlockState,
    ) {
    }

    /// A block event of a claimed block is due (`#[orewyn::block_event]`).
    #[cfg(orewyn_blocks)]
    fn block_event(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _id: u8,
        _param: u8,
    ) {
    }

    /// A moving block at a claimed block goes on (`#[orewyn::moving_tick]`).
    #[cfg(orewyn_blocks)]
    fn moving_tick(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) {
    }

    /// A player right-clicks a claimed block (`#[orewyn::use_block]`). Return true to take the use.
    #[cfg(orewyn_blocks)]
    fn use_block(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _used: crate::blocks::BlockUse,
        _item: &str,
    ) -> bool {
        false
    }

    /// A timer of this copy is due ([`crate::schedule`], `#[orewyn::timer]`).
    fn timer(&mut self, _ctx: &mut Ctx, _name: &str) {}

    /// A line that the plugin ran with a tag gave its result (`#[orewyn::command_ran]`).
    fn command_ran(&mut self, _ctx: &mut Ctx, _ran: &crate::cmd::Ran) {}

    /// The values of words that [`Ctx::resolve`] asked for (`#[orewyn::resolved]`).
    fn resolved(&mut self, _ctx: &mut Ctx, _resolved: &crate::cmd::Resolved) {}

    /// The database answered a request of this copy.
    fn database(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<crate::db::Output>>) {}

    /// Paths that this copy asked for were found.
    fn pathed(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<crate::paths::PathAnswer>>) {}

    /// What mobs see, which [`Ctx::sense`] asked for (`#[orewyn::sensed]`).
    fn sensed(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<crate::sensors::SenseAnswer>>) {
    }

    /// What the listeners of the plugin heard ([`Ctx::set_listeners`], `#[orewyn::heard]`).
    fn heard(&mut self, _ctx: &mut Ctx, _heard: &[crate::vibrations::Heard]) {}

    /// A structure search of this copy ended.
    fn located(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Option<crate::BlockPos>>) {}

    /// The picture of a render of this copy ([`crate::images`]).
    fn rendered(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<u8>>) {}
    /// Computes the result of a job, in a copy of its own ([`crate::jobs`], `#[orewyn::job]`).
    ///
    /// # Errors
    ///
    /// Why there is no result. The plugin that started the job reads it.
    fn job(&mut self, _ctx: &mut Ctx, _input: &[u8]) -> Result<Vec<u8>, Error> {
        Err(Error::new("the plugin has no job handler"))
    }

    /// A job of this copy ended (`#[orewyn::job_done]`).
    fn job_done(&mut self, _ctx: &mut Ctx, _done: &crate::Answer<Vec<u8>>) {}

    /// The answer of a cluster call (`#[orewyn::cluster_done]`, [`crate::cluster`]).
    fn cluster_done(&mut self, _ctx: &mut Ctx, _answer: &crate::Answer<crate::cluster::Plain>) {}

    /// The answer of a profile lookup of this copy ([`crate::profiles`]).
    fn profiled(
        &mut self,
        _ctx: &mut Ctx,
        _reply: &crate::Answer<Option<crate::profiles::Profile>>,
    ) {
    }

    /// A file of the plugin's folder changed ([`crate::settings`]).
    fn settings_changed(&mut self, _ctx: &mut Ctx, _changed: &crate::settings::SettingsChanged) {}

    /// The answer of an HTTP request of this copy ([`crate::http`]).
    fn http_reply(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<crate::http::Response>) {}

    /// An HTTP request for this plugin.
    fn http(&mut self, _ctx: &mut Ctx, _request: &crate::http::Incoming) {}

    /// The chunks of [`crate::Ctx::fetch_chunks`] can be read, during this tick only.
    fn fetched(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<bool>>) {}

    /// A claim of a point of interest that this copy asked for was answered
    /// (`#[orewyn::point_claimed]`).
    fn point_claimed(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<bool>) {}
    /// A search for the nearest biome or point of interest ended (`#[orewyn::located_nearest]`).
    fn located_nearest(
        &mut self,
        _ctx: &mut Ctx,
        _reply: &crate::Answer<Option<crate::blocks::Nearest>>,
    ) {
    }
    /// Points of interest that this copy asked for were found (`#[orewyn::points_found]`).
    fn points_found(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<crate::BlockPos>>) {}

    /// Data that this copy asked for was read (`#[orewyn::data_read]`): every value that the
    /// path selected.
    fn data_read(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<crate::nbt_data::Tag>>) {}

    /// The item slots of an entity that this copy asked for were read
    /// (`#[orewyn::item_slots_read]`).
    fn item_slots_read(
        &mut self,
        _ctx: &mut Ctx,
        _reply: &crate::Answer<crate::inventory::ItemSlots>,
    ) {
    }

    /// Runs once a tick without decide work, for systems on queries and columns. The host
    /// ticks a copy only if it has a query, or a message or a due timer waits for it.
    fn tick(&mut self, _ctx: &mut Ctx) {}
}
