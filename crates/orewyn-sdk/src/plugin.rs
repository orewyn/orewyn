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
mod asks;
pub use asks::AskHandlers;
mod blocks;
pub use blocks::BlockHandlers;
mod composts;
mod minecarts;
mod stations;
mod strikes;
pub use composts::CompostHandlers;
pub use minecarts::MinecartHandlers;
pub use stations::StationHandlers;
pub use strikes::StrikeHandlers;

/// What a plugin does with each call. Every method has a default that does nothing.
/// `#[orewyn::handlers]` writes the methods that the plugin has.
#[diagnostic::on_unimplemented(
    message = "`{Self}` has no handlers block",
    label = "add `#[orewyn::handlers]` to an impl block of this plugin (it can be empty)"
)]
pub trait Handlers: BlockHandlers {
    /// Whether the plugin subscribes to `orewyn:instance/tick` for [`Handlers::tick`].
    /// `#[orewyn::handlers]` sets it for a `#[orewyn::tick]` system. A plugin without the
    /// subscription is not called for the tick, whatever its queries.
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

    /// A timer of this copy is due ([`crate::schedule`], `#[orewyn::timer]`).
    fn timer(&mut self, _ctx: &mut Ctx, _name: &str) {}

    /// A line that the plugin ran with a tag gave its result (`#[orewyn::command_ran]`).
    fn command_ran(&mut self, _ctx: &mut Ctx, _ran: &crate::cmd::Ran) {}

    /// A game test that the plugin ran ended (`#[orewyn::test_ended]`, [`crate::game_tests`]).
    fn test_ended(&mut self, _ctx: &mut Ctx, _ended: &crate::game_tests::Ended) {}

    /// The values of words that [`Ctx::resolve`] asked for (`#[orewyn::resolved]`).
    fn resolved(&mut self, _ctx: &mut Ctx, _resolved: &crate::cmd::Resolved) {}
    /// The commands that [`Ctx::fetch_commands`] asked for (`#[orewyn::fetched_commands]`).
    fn fetched_commands(&mut self, _ctx: &mut Ctx, _listed: &crate::cmd::Listed) {}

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

    /// A reload of the data packs that this copy asked for ended
    /// (`#[orewyn::data_packs_reloaded]`, [`crate::data_packs`]).
    fn data_packs_reloaded(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<()>) {}

    /// A save that this copy asked for ended (`#[orewyn::saved]`). It is an error when not
    /// everything was written.
    fn saved(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<()>) {}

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
    /// A generator answered with biomes (`#[orewyn::fetched_biomes]`).
    fn fetched_biomes(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<Vec<u32>>) {}
    /// Bone meal or a tree that this copy asked for was carried out (`#[orewyn::grew]`):
    /// whether the block took it.
    fn grew(&mut self, _ctx: &mut Ctx, _reply: &crate::Answer<bool>) {}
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

    /// Runs when `orewyn:instance/tick` reaches the plugin, for systems on queries and
    /// columns: after the other events and the messages of that call. [`Ctx::tick`] is the
    /// number of the tick and [`Ctx::elapsed_ticks`] the ticks that the event stands for.
    fn tick(&mut self, _ctx: &mut Ctx) {}
}
