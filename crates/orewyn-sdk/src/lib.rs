//! Preview: this API changes before 0.7.3.
//!
//! The Rust SDK for orewyn plugins. A plugin is a WebAssembly component; this
//! crate is the thin, typed layer between your code and the bindings of the
//! host's WIT. It adds no behaviour that the host does not have: every call
//! goes through the host.
//!
//! Plugin code is `no_std`: a plugin has no clock, no threads and no sockets,
//! and the SDK offers no API for them. Use the [`prelude`], which brings
//! `String`, `Vec`, `format!` and `vec!` from `alloc`.
//!
//! | Module | What it wraps |
//! |---|---|
//! | [`baked`] | A world painted by the plugin, for a world generator |
//! | [`plugin`] | The plugin type, start, scope context |
//! | [`events`] | Typed events and decision builders |
//! | [`contracts`] | Typed calls to contracts |
//! | [`components`] | Typed slices over query columns, write columns |
//! | [`cmd`] | Commands: `#[orewyn::command]`, typed arguments, replies |
//! | [`commands`] | The command buffer: log, raise |
//! | [`telemetry`] | A logger, a meter and a tracer |
//! | [`messages`] | The host message bus |
//! | [`mobs`] | Mobs of your own: goals, brains, walking paths and moving |
//! | [`schedule`] | Timers: run a handler later or on a repeat |
//! | [`storage`] | Saving and exporting worlds |
//! | [`structures`] | Finding structures |
//! | [`paths`] | Finding paths for mobs |
//! | [`rays`] | What a line meets first: blocks, entities and players |
//! | [`sensors`] | What mobs see around them |
//! | [`images`] | Rendering pictures of a world |
//! | [`jobs`] | Long calculations beside the tick |
//! | [`cluster`] | Calls of contracts that the whole cluster shares |
//! | [`profiles`] | The profiles and skins of players, online or not |
//! | [`placeholders`] | Named texts that plugins show each other's players |
//! | [`advancements`], [`progress`] | Advancements, and a player's advancements, statistics and toasts |
//! | [`loot`], [`recipe`] | Loot tables and recipes |
//! | `vanilla_data` | The extracted vanilla data: tags, structures, loot tables |
//! | `old_chunks` | The chunks of an older version, for a generator that blends |
//! | [`http`] | Serving HTTP through the instance |
//! | [`instance`] | Facts about the instance: offline mode |
//! | [`dialogs`] | Dialogs with text, items, inputs and buttons |
//! | [`resource_packs`] | Resource packs offered in play |
//! | [`items`] | Item stacks with names, lore, heads and model data |
//! | [`inventory`] | What players carry and what containers hold |
//! | [`menus`] | Menus with named items, and stations with no block |
//! | [`hooks`] | Save, restore, merge and split hooks |
//! | [`random`] | The seeded generator |
//! | [`text`] | Text components and the `text!` macro |
//! | [`particles`] | Particles with options, in frames |
//! | [`schematic`], [`structure_file`] | Sponge schematics and vanilla structure files |
//!
//! ```
//! use orewyn::prelude::*;
//!
//! #[derive(Default)]
//! struct Greeter {
//!     pings: u32,
//! }
//!
//! impl Plugin for Greeter {
//!     const ID: &'static str = "acme:greeter";
//! }
//!
//! impl Greeter {
//!     fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
//!         self.pings += 1;
//!         Decisions::new().set_motd(text!("Ping number {}", self.pings))
//!     }
//! }
//! # let mut g = Greeter::default();
//! # let _ = &mut g;
//! ```
#![no_std]
#![deny(unsafe_code)]
#![deny(missing_docs)]

extern crate alloc;

pub mod advancements;
pub mod baked;
pub mod blocks;
pub mod clients;
pub mod cluster;
pub mod cmd;
pub mod commands;
pub mod components;
pub mod contracts;
mod ctx;
pub mod data;
pub mod db;
pub mod dialogs;
pub mod display;
pub mod entities;
mod error;
pub mod events;
mod export;
pub mod handles;
pub mod hooks;
pub mod http;
pub mod images;
pub mod instance;
pub mod inventory;
pub mod items;
pub mod jobs;
pub mod loot;
pub mod manifest;
pub mod menus;
pub mod messages;
pub mod mobs;
pub mod npcs;
#[cfg(orewyn_worlds)]
pub mod old_chunks;
pub mod particles;
pub mod paths;
pub mod placeholders;
#[cfg(orewyn_worlds)]
pub mod players;
pub mod plugin;
#[cfg(any(orewyn_worlds, test))]
mod position;
pub mod profiles;
pub mod progress;
pub mod random;
pub mod rays;
pub mod recipe;
pub mod registry;
pub mod resource_packs;
pub mod rt;
pub mod saved_worlds;
pub mod schedule;
mod scope;
pub mod sensors;
pub mod settings;
pub mod storage;
pub mod structures;
#[cfg(orewyn_log)]
pub mod telemetry;
pub mod temporary;
#[cfg(orewyn_worlds)]
pub mod vanilla_data;
pub mod world_settings;
/// The plugin test harness: scenarios, observations and scope comparison.
#[cfg(feature = "test")]
pub mod test {
    pub use instance::tools::harness::*;
}
pub mod text;
mod vec3;
#[doc(hidden)]
// The allow list of `orewyn-guest`'s bindings: a plugin with its own WIT gets them here.
#[allow(
    warnings,
    clippy::all,
    clippy::pedantic,
    clippy::restriction,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    missing_docs,
    unsafe_code,
    reason = "generated by wit-bindgen"
)]
pub mod world;

pub use ctx::{Ctx, Query};
pub use error::Error;
pub use orewyn_macros::{command, contract, handlers, plugin, provides, suggests};
/// The chunk model and the bytes that the world generator contract carries (`orewyn-world`), for a plugin
/// that implements `orewyn:world-gen/api`. See the [generators guide](https://github.com/orewyn/orewyn/blob/main/docs/guides/sdk/generators.md).
pub use orewyn_shared::world as chunks;
pub use orewyn_shared::world::BlockPos;
pub use orewyn_shared::{nbt, schematic, structure_file};
pub use scope::Scope;
pub use vec3::Vec3;

/// What the macros expand to. Not for plugin code.
#[doc(hidden)]
pub mod __private {
    pub use alloc::boxed::Box;
    pub use alloc::format;
    pub use alloc::string::String;
    pub use alloc::vec::Vec;
}

/// One import for plugin code: `use orewyn::prelude::*;`.
pub mod prelude {
    pub use alloc::borrow::ToOwned;
    pub use alloc::boxed::Box;
    pub use alloc::format;
    pub use alloc::string::{String, ToString};
    pub use alloc::vec;
    pub use alloc::vec::Vec;

    #[cfg(orewyn_worlds)]
    pub use crate::blocks::Explosion;
    pub use crate::blocks::{BiomeId, BlockState, BoxMove, HeightKind};
    pub use crate::clients::{Abilities, ClientInfo, GameMode, Ride, Stance};
    pub use crate::cmd::Command;
    pub use crate::commands::Level;
    pub use crate::components::{Row, Rows};
    #[cfg(orewyn_worlds)]
    pub use crate::data::Data;
    pub use crate::data::DataValue;
    pub use crate::dialogs::{AfterAction, Dialog, DialogButton, DialogInput};
    pub use crate::display::{BarColor, Sound, SoundCategory, TabEntry, Team, Weather};
    #[cfg(orewyn_worlds)]
    pub use crate::entities::EntityState;
    pub use crate::events::{
        AdvancementDone, AdvancementLoad, AdvancementRevoke, AdvancementReward, BlockBurn,
        BlockDecay, BlockDrop, BlockExplode, BlockFace, BlockFade, BlockFlow, BlockForm, BlockGrow,
        BlockIgnite, BlockPiston, BlockSpread, BlockUpdate, Cancellable, ClickMode, Decisions,
        DialogValue, DigStage, DismountReason, EventEntity, GameModeCause, Hand, HitTarget, Kind,
        LightningCause, LightningStrike, LootLoad, Modifier, PackState, PlayerAttack,
        PlayerBreakBlock, PlayerChat, PlayerCommand, PlayerCommandSuggest, PlayerConnection,
        PlayerConsumeItem, PlayerContainerClick, PlayerContainerClose, PlayerContainerCraft,
        PlayerContainerDrag, PlayerContainerOpen, PlayerCustomClick, PlayerDamage,
        PlayerDamageItem, PlayerDeath, PlayerDialogAnswer, PlayerDig, PlayerDismount,
        PlayerDropItem, PlayerEffectChange, PlayerExertion, PlayerGameMode, PlayerHeldSlot,
        PlayerIgnite, PlayerInteractEntity, PlayerJoin, PlayerJump, PlayerLogin, PlayerMenuClick,
        PlayerMenuClosed, PlayerMenuText, PlayerMessageClick, PlayerMount, PlayerMove,
        PlayerPayload, PlayerPickupItem, PlayerPlaceBlock, PlayerPong, PlayerPortal, PlayerPush,
        PlayerResourcePack, PlayerRespawn, PlayerRespawnPoint, PlayerSettings, PlayerSignAnswer,
        PlayerSleep, PlayerSwapHands, PlayerSwing, PlayerTeleport, PlayerToggleFlight,
        PlayerToggleGlide, PlayerToggleSneak, PlayerToggleSprint, PlayerUseBucket, PlayerUseItem,
        PlayerUseOnBlock, PlayerVehicleMove, PlayerWake, PortalKind, Reaction, RecipeLoad,
        SampleEntry, StatisticChange, StatusPing, StatusView, Step, TargetEntity, TeleportCause,
        Value, WakeReason, WorldEvent, WorldEventKind, WorldSetting,
    };
    pub use crate::handles::{PlayerHandle, WorldHandle};
    pub use crate::hooks::{RegionHooks, StateEntry, StateHooks, StateKey};
    pub use crate::inventory::Container;
    pub use crate::items::{Item, slot};
    pub use crate::menus::{Menu, MenuItem, Screen, Station};
    pub use crate::messages::Message;
    pub use crate::npcs::{Npc, NpcAnimation, NpcSlot};
    #[cfg(orewyn_worlds)]
    pub use crate::players::{StatusEffect, Vitals};
    pub use crate::plugin::{Handlers, Plugin};
    pub use crate::progress::{Advancement, Frame, StatKind};
    pub use crate::random::Random;
    pub use crate::registry::{BlockProperties, ItemProperties};
    pub use crate::resource_packs::ResourcePack;
    pub use crate::saved_worlds::SavedWorldOptions;
    pub use crate::storage::ExportFormat;
    pub use crate::temporary::WorldOptions;
    pub use crate::text::{Span, Text};
    pub use crate::world_settings::{BorderHarm, Difficulty, WorldBorder};
    pub use crate::{BlockPos, Ctx, Error, Query, Scope, Vec3, text};
}

#[cfg(doctest)]
mod guides;
