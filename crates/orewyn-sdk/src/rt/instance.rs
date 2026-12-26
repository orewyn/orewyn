//! The object-safe view of a plugin.
#![allow(
    clippy::missing_errors_doc,
    reason = "each method forwards to a documented hook"
)]

use alloc::vec::Vec;
use core::any::Any;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::convert::RawReaction;
use crate::events::{Decision, Raised, WorldEvent};
use crate::hooks::{RegionHooks, StateEntry, StateHooks};
use crate::messages::Message;
use crate::plugin::{Handlers, Plugin};

/// Every plugin that has handlers and hooks is an instance. Not for plugin code.
pub trait Instance: Any {
    /// See [`Handlers::start`].
    fn start(&mut self, ctx: &mut Ctx) -> Result<(), Error>;
    /// See [`Handlers::decide`].
    fn decide(&mut self, ctx: &mut Ctx, event: &Raised) -> Option<Vec<Decision>>;
    /// See [`Handlers::react`].
    fn react(&mut self, ctx: &mut Ctx, reaction: &RawReaction);
    /// See [`Handlers::world_event`].
    fn world_event(&mut self, ctx: &mut Ctx, event: &WorldEvent);
    /// See [`Handlers::random_tick`].
    #[cfg(orewyn_blocks)]
    fn random_tick(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    );
    /// See [`Handlers::message`].
    fn message(&mut self, ctx: &mut Ctx, message: &Message);
    /// See [`Handlers::timer`].
    fn timer(&mut self, ctx: &mut Ctx, name: &str);
    /// See [`Handlers::database`].
    fn database(&mut self, ctx: &mut Ctx, reply: &crate::db::Reply);
    /// See [`Handlers::pathed`].
    fn pathed(&mut self, ctx: &mut Ctx, reply: &crate::paths::Pathed);
    /// See [`Handlers::sensed`].
    fn sensed(&mut self, ctx: &mut Ctx, reply: &crate::sensors::Sensing);
    /// See [`Handlers::located`].
    fn located(&mut self, ctx: &mut Ctx, reply: &crate::structures::Located);
    /// Gives the plugin a rendered picture.
    fn rendered(&mut self, ctx: &mut Ctx, reply: &crate::images::Rendered);
    /// See [`Handlers::job`].
    fn job(&mut self, ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error>;
    /// See [`Handlers::job_done`].
    fn job_done(&mut self, ctx: &mut Ctx, done: &crate::jobs::Done);
    /// See [`Handlers::cluster_done`].
    fn cluster_done(&mut self, ctx: &mut Ctx, answer: &crate::cluster::Answer);
    /// See [`Handlers::settings_changed`].
    fn settings_changed(&mut self, ctx: &mut Ctx, changed: &crate::settings::SettingsChanged);
    /// See [`Handlers::profiled`].
    fn profiled(&mut self, ctx: &mut Ctx, reply: &crate::profiles::Profiled);
    /// See [`Handlers::http_reply`].
    fn http_reply(&mut self, ctx: &mut Ctx, reply: &crate::http::Reply);
    /// See [`Handlers::http`].
    fn http(&mut self, ctx: &mut Ctx, request: &crate::http::Incoming);
    /// See [`Handlers::fetched`].
    fn fetched(&mut self, ctx: &mut Ctx, reply: &crate::blocks::Fetched);
    /// See [`Handlers::tick`].
    fn tick(&mut self, ctx: &mut Ctx);
    /// See [`StateHooks::save`].
    fn save(&mut self, ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error>;
    /// See [`StateHooks::restore`].
    fn restore(&mut self, ctx: &mut Ctx, from: &str, entries: Vec<StateEntry>)
    -> Result<(), Error>;
    /// See [`RegionHooks::merge_out`].
    fn merge_out(&mut self, ctx: &mut Ctx) -> Result<Vec<u8>, Error>;
    /// See [`RegionHooks::merge_in`].
    fn merge_in(&mut self, ctx: &mut Ctx, source: u64, state: &[u8]) -> Result<(), Error>;
    /// See [`RegionHooks::split_out`].
    fn split_out(
        &mut self,
        ctx: &mut Ctx,
        target: u64,
        sections: &[(i32, i32)],
    ) -> Result<Vec<u8>, Error>;
    /// See [`RegionHooks::split_in`].
    fn split_in(&mut self, ctx: &mut Ctx, source: u64, state: &[u8]) -> Result<(), Error>;
    /// The plugin as `Any`.
    fn as_any(&mut self) -> &mut dyn Any;
}

impl<P: Plugin + Handlers + StateHooks + RegionHooks> Instance for P {
    fn start(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        Handlers::start(self, ctx)
    }
    fn decide(&mut self, ctx: &mut Ctx, event: &Raised) -> Option<Vec<Decision>> {
        Handlers::decide(self, ctx, event)
    }
    fn react(&mut self, ctx: &mut Ctx, reaction: &RawReaction) {
        Handlers::react(self, ctx, reaction);
    }
    fn world_event(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        Handlers::world_event(self, ctx, event);
    }
    #[cfg(orewyn_blocks)]
    fn random_tick(
        &mut self,
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    ) {
        Handlers::random_tick(self, ctx, level, at);
    }

    fn message(&mut self, ctx: &mut Ctx, message: &Message) {
        Handlers::message(self, ctx, message);
    }
    fn timer(&mut self, ctx: &mut Ctx, name: &str) {
        Handlers::timer(self, ctx, name);
    }
    fn database(&mut self, ctx: &mut Ctx, reply: &crate::db::Reply) {
        Handlers::database(self, ctx, reply);
    }
    fn pathed(&mut self, ctx: &mut Ctx, reply: &crate::paths::Pathed) {
        Handlers::pathed(self, ctx, reply);
    }

    fn sensed(&mut self, ctx: &mut Ctx, reply: &crate::sensors::Sensing) {
        Handlers::sensed(self, ctx, reply);
    }
    fn located(&mut self, ctx: &mut Ctx, reply: &crate::structures::Located) {
        Handlers::located(self, ctx, reply);
    }

    fn rendered(&mut self, ctx: &mut Ctx, reply: &crate::images::Rendered) {
        Handlers::rendered(self, ctx, reply);
    }
    fn job(&mut self, ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error> {
        Handlers::job(self, ctx, input)
    }
    fn job_done(&mut self, ctx: &mut Ctx, done: &crate::jobs::Done) {
        Handlers::job_done(self, ctx, done);
    }
    fn cluster_done(&mut self, ctx: &mut Ctx, answer: &crate::cluster::Answer) {
        Handlers::cluster_done(self, ctx, answer);
    }
    fn settings_changed(&mut self, ctx: &mut Ctx, changed: &crate::settings::SettingsChanged) {
        Handlers::settings_changed(self, ctx, changed);
    }
    fn profiled(&mut self, ctx: &mut Ctx, reply: &crate::profiles::Profiled) {
        Handlers::profiled(self, ctx, reply);
    }
    fn http_reply(&mut self, ctx: &mut Ctx, reply: &crate::http::Reply) {
        Handlers::http_reply(self, ctx, reply);
    }
    fn http(&mut self, ctx: &mut Ctx, request: &crate::http::Incoming) {
        Handlers::http(self, ctx, request);
    }

    fn fetched(&mut self, ctx: &mut Ctx, reply: &crate::blocks::Fetched) {
        Handlers::fetched(self, ctx, reply);
    }
    fn tick(&mut self, ctx: &mut Ctx) {
        Handlers::tick(self, ctx);
    }
    fn save(&mut self, ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error> {
        StateHooks::save(self, ctx)
    }
    fn restore(
        &mut self,
        ctx: &mut Ctx,
        from: &str,
        entries: Vec<StateEntry>,
    ) -> Result<(), Error> {
        StateHooks::restore(self, ctx, from, entries)
    }
    fn merge_out(&mut self, ctx: &mut Ctx) -> Result<Vec<u8>, Error> {
        RegionHooks::merge_out(self, ctx)
    }
    fn merge_in(&mut self, ctx: &mut Ctx, source: u64, state: &[u8]) -> Result<(), Error> {
        RegionHooks::merge_in(self, ctx, source, state)
    }
    fn split_out(
        &mut self,
        ctx: &mut Ctx,
        target: u64,
        sections: &[(i32, i32)],
    ) -> Result<Vec<u8>, Error> {
        RegionHooks::split_out(self, ctx, target, sections)
    }
    fn split_in(&mut self, ctx: &mut Ctx, source: u64, state: &[u8]) -> Result<(), Error> {
        RegionHooks::split_in(self, ctx, source, state)
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}
