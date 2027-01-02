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

// Declares an object-safe trait with the hooks of a handler trait. Each type with the bounds
// forwards each method to the hook of the same name.
macro_rules! forwarded {
    (
        $(#[$meta:meta])*
        trait $name:ident $(: $($super:path),+)?;
        impl for $($bound:path),+ => $handlers:ident;
        $($(#[$attr:meta])* fn $hook:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;)*
    ) => {
        $(#[$meta])*
        pub trait $name $(: $($super +)+)? {
            $($(#[$attr])* fn $hook(&mut self, $($arg: $ty),*) $(-> $ret)?;)*
        }

        impl<P: $($bound +)+> $name for P {
            $($(#[$attr])* fn $hook(&mut self, $($arg: $ty),*) $(-> $ret)? {
                $handlers::$hook(self, $($arg),*)
            })*
        }
    };
}

mod asks;
mod blocks;
mod composts;
mod minecarts;
mod stations;
mod strikes;

/// The state of an instance, for a hot reload.
pub trait State: Any {
    /// See [`StateHooks::save`].
    fn save(&mut self, ctx: &mut Ctx) -> Result<Vec<u8>, Error>;
    /// See [`StateHooks::restore`].
    fn restore(&mut self, ctx: &mut Ctx, from: &str, state: Vec<u8>) -> Result<(), Error>;
    /// The plugin as `Any`.
    fn as_any(&mut self) -> &mut dyn Any;
}

impl<P: StateHooks + Any> State for P {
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

forwarded! {
    /// Every plugin that has handlers and hooks is an instance. Not for plugin code.
    trait Instance: State, BlockInstance;
    impl for Plugin, Handlers, StateHooks => Handlers;
    /// See [`Handlers::start`].
    fn start(ctx: &mut Ctx) -> Result<(), Error>;
    /// See [`Handlers::decide`].
    fn decide(ctx: &mut Ctx, event: &Raised) -> Option<Vec<Decision>>;
    /// See [`Handlers::react`].
    fn react(ctx: &mut Ctx, reaction: &RawReaction);
    /// See [`Handlers::world_event`].
    fn world_event(ctx: &mut Ctx, event: &WorldEvent);
    /// See [`Handlers::command_ran`].
    fn command_ran(ctx: &mut Ctx, ran: &crate::cmd::Ran);
    /// See [`Handlers::test_ended`].
    fn test_ended(ctx: &mut Ctx, ended: &crate::game_tests::Ended);
    /// The answer of words to resolve.
    fn resolved(ctx: &mut Ctx, resolved: &crate::cmd::Resolved);
    /// See [`Handlers::fetched_commands`].
    fn fetched_commands(ctx: &mut Ctx, listed: &crate::cmd::Listed);
    /// See [`Handlers::timer`].
    fn timer(ctx: &mut Ctx, name: &str);
    /// See [`Handlers::database`].
    fn database(ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::db::Output>>);
    /// See [`Handlers::pathed`].
    fn pathed(ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::paths::PathAnswer>>);
    /// See [`Handlers::sensed`].
    fn sensed(ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::sensors::SenseAnswer>>);
    /// See [`Handlers::heard`].
    fn heard(ctx: &mut Ctx, heard: &[crate::vibrations::Heard]);
    /// See [`Handlers::saved`].
    fn saved(ctx: &mut Ctx, reply: &crate::Answer<()>);
    /// See [`Handlers::located`].
    fn located(ctx: &mut Ctx, reply: &crate::Answer<Option<crate::BlockPos>>);
    /// Gives the plugin a rendered picture.
    fn rendered(ctx: &mut Ctx, reply: &crate::Answer<Vec<u8>>);
    /// See [`Handlers::job`].
    fn job(ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error>;
    /// See [`Handlers::job_done`].
    fn job_done(ctx: &mut Ctx, done: &crate::Answer<Vec<u8>>);
    /// See [`Handlers::data_packs_reloaded`].
    fn data_packs_reloaded(ctx: &mut Ctx, reply: &crate::Answer<()>);
    /// See [`Handlers::cluster_done`].
    fn cluster_done(ctx: &mut Ctx, answer: &crate::Answer<crate::cluster::Plain>);
    /// See [`Handlers::settings_changed`].
    fn settings_changed(ctx: &mut Ctx, changed: &crate::settings::SettingsChanged);
    /// See [`Handlers::profiled`].
    fn profiled(ctx: &mut Ctx, reply: &crate::Answer<Option<crate::profiles::Profile>>);
    /// See [`Handlers::http_reply`].
    fn http_reply(ctx: &mut Ctx, reply: &crate::Answer<crate::http::Response>);
    /// See [`Handlers::http`].
    fn http(ctx: &mut Ctx, request: &crate::http::Incoming);
    /// See [`Handlers::fetched`].
    fn fetched(ctx: &mut Ctx, reply: &crate::Answer<Vec<bool>>);
    /// See [`Handlers::point_claimed`].
    fn point_claimed(ctx: &mut Ctx, reply: &crate::Answer<bool>);
    /// See [`Handlers::fetched_biomes`].
    fn fetched_biomes(ctx: &mut Ctx, reply: &crate::Answer<Vec<u32>>);
    /// See [`Handlers::grew`].
    fn grew(ctx: &mut Ctx, reply: &crate::Answer<bool>);
    /// See [`Handlers::located_nearest`].
    fn located_nearest(ctx: &mut Ctx, reply: &crate::Answer<Option<crate::blocks::Nearest>>);
    /// See [`Handlers::points_found`].
    fn points_found(ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::BlockPos>>);
    /// See [`Handlers::data_read`].
    fn data_read(ctx: &mut Ctx, reply: &crate::Answer<Vec<crate::nbt_data::Tag>>);
    /// See [`Handlers::item_slots_read`].
    fn item_slots_read(ctx: &mut Ctx, reply: &crate::Answer<crate::inventory::ItemSlots>);
    /// See [`Handlers::tick`].
    fn tick(ctx: &mut Ctx);
}
