//! The object-safe view of a plugin.
#![allow(
    clippy::missing_errors_doc,
    reason = "each method forwards to a documented hook"
)]

use alloc::vec::Vec;
use core::any::Any;

use self::blocks::BlockInstance;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::events::convert::RawReaction;
use crate::events::{Decision, Raised, WorldEvent};
use crate::hooks::StateHooks;
use crate::plugin::{Handlers, Plugin};

mod blocks;
mod stations;

/// Every plugin that has handlers and hooks is an instance. Not for plugin code.
pub trait Instance: Any + BlockInstance {
    /// See [`Handlers::start`].
    fn start(&mut self, ctx: &mut Ctx) -> Result<(), Error>;
    /// See [`Handlers::decide`].
    fn decide(&mut self, ctx: &mut Ctx, event: &Raised) -> Option<Vec<Decision>>;
    /// See [`Handlers::react`].
    fn react(&mut self, ctx: &mut Ctx, reaction: &RawReaction);
    /// See [`Handlers::world_event`].
    fn world_event(&mut self, ctx: &mut Ctx, event: &WorldEvent);
    /// See [`Handlers::command_ran`].
    fn command_ran(&mut self, ctx: &mut Ctx, ran: &crate::cmd::Ran);
    /// The answer of words to resolve.
    fn resolved(&mut self, ctx: &mut Ctx, resolved: &crate::cmd::Resolved);
    /// See [`Handlers::timer`].
    fn timer(&mut self, ctx: &mut Ctx, name: &str);
    /// See [`Handlers::database`].
    fn database(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::db::Output>>);
    /// See [`Handlers::pathed`].
    fn pathed(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::paths::PathAnswer>>);
    /// See [`Handlers::sensed`].
    fn sensed(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::sensors::SenseAnswer>>);
    /// See [`Handlers::heard`].
    fn heard(&mut self, ctx: &mut Ctx, heard: &[crate::vibrations::Heard]);
    /// See [`Handlers::located`].
    fn located(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Option<crate::BlockPos>>);
    /// Gives the plugin a rendered picture.
    fn rendered(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<u8>>);
    /// See [`Handlers::job`].
    fn job(&mut self, ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error>;
    /// See [`Handlers::job_done`].
    fn job_done(&mut self, ctx: &mut Ctx, done: &crate::Answer<Vec<u8>>);
    /// See [`Handlers::cluster_done`].
    fn cluster_done(&mut self, ctx: &mut Ctx, answer: &crate::Answer<crate::cluster::Plain>);
    /// See [`Handlers::settings_changed`].
    fn settings_changed(&mut self, ctx: &mut Ctx, changed: &crate::settings::SettingsChanged);
    /// See [`Handlers::profiled`].
    fn profiled(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Option<crate::profiles::Profile>>);
    /// See [`Handlers::http_reply`].
    fn http_reply(&mut self, ctx: &mut Ctx, reply: &crate::Answer<crate::http::Response>);
    /// See [`Handlers::http`].
    fn http(&mut self, ctx: &mut Ctx, request: &crate::http::Incoming);
    /// See [`Handlers::fetched`].
    fn fetched(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<bool>>);
    /// See [`Handlers::point_claimed`].
    fn point_claimed(&mut self, ctx: &mut Ctx, reply: &crate::Answer<bool>);
    /// See [`Handlers::points_found`].
    fn points_found(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::BlockPos>>);
    /// See [`Handlers::data_read`].
    fn data_read(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::nbt_data::Tag>>);
    /// See [`Handlers::tick`].
    fn tick(&mut self, ctx: &mut Ctx);
    /// See [`StateHooks::save`].
    fn save(&mut self, ctx: &mut Ctx) -> Result<Vec<u8>, Error>;
    /// See [`StateHooks::restore`].
    fn restore(&mut self, ctx: &mut Ctx, from: &str, state: Vec<u8>) -> Result<(), Error>;
    /// The plugin as `Any`.
    fn as_any(&mut self) -> &mut dyn Any;
}

impl<P: Plugin + Handlers + StateHooks> Instance for P {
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
    fn command_ran(&mut self, ctx: &mut Ctx, ran: &crate::cmd::Ran) {
        Handlers::command_ran(self, ctx, ran);
    }

    fn resolved(&mut self, ctx: &mut Ctx, resolved: &crate::cmd::Resolved) {
        Handlers::resolved(self, ctx, resolved);
    }

    fn timer(&mut self, ctx: &mut Ctx, name: &str) {
        Handlers::timer(self, ctx, name);
    }
    fn database(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::db::Output>>) {
        Handlers::database(self, ctx, reply);
    }
    fn pathed(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::paths::PathAnswer>>) {
        Handlers::pathed(self, ctx, reply);
    }

    fn sensed(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::sensors::SenseAnswer>>) {
        Handlers::sensed(self, ctx, reply);
    }
    fn heard(&mut self, ctx: &mut Ctx, heard: &[crate::vibrations::Heard]) {
        Handlers::heard(self, ctx, heard);
    }
    fn located(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Option<crate::BlockPos>>) {
        Handlers::located(self, ctx, reply);
    }

    fn rendered(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<u8>>) {
        Handlers::rendered(self, ctx, reply);
    }
    fn job(&mut self, ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error> {
        Handlers::job(self, ctx, input)
    }
    fn job_done(&mut self, ctx: &mut Ctx, done: &crate::Answer<Vec<u8>>) {
        Handlers::job_done(self, ctx, done);
    }
    fn cluster_done(&mut self, ctx: &mut Ctx, answer: &crate::Answer<crate::cluster::Plain>) {
        Handlers::cluster_done(self, ctx, answer);
    }
    fn settings_changed(&mut self, ctx: &mut Ctx, changed: &crate::settings::SettingsChanged) {
        Handlers::settings_changed(self, ctx, changed);
    }
    fn profiled(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Option<crate::profiles::Profile>>) {
        Handlers::profiled(self, ctx, reply);
    }
    fn http_reply(&mut self, ctx: &mut Ctx, reply: &crate::Answer<crate::http::Response>) {
        Handlers::http_reply(self, ctx, reply);
    }
    fn http(&mut self, ctx: &mut Ctx, request: &crate::http::Incoming) {
        Handlers::http(self, ctx, request);
    }

    fn fetched(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<bool>>) {
        Handlers::fetched(self, ctx, reply);
    }
    fn point_claimed(&mut self, ctx: &mut Ctx, reply: &crate::Answer<bool>) {
        Handlers::point_claimed(self, ctx, reply);
    }

    fn points_found(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::BlockPos>>) {
        Handlers::points_found(self, ctx, reply);
    }
    fn data_read(&mut self, ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::nbt_data::Tag>>) {
        Handlers::data_read(self, ctx, reply);
    }
    fn tick(&mut self, ctx: &mut Ctx) {
        Handlers::tick(self, ctx);
    }
    fn save(&mut self, ctx: &mut Ctx) -> Result<Vec<u8>, Error> {
        StateHooks::save(self, ctx)
    }
    fn restore(&mut self, ctx: &mut Ctx, from: &str, state: Vec<u8>) -> Result<(), Error> {
        StateHooks::restore(self, ctx, from, state)
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}
