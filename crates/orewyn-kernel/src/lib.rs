//! The kernel: the entity and component store, the 20 TPS tick loop, the
//! queries that give plugins their data, and the plugin scheduler.
//!
//! The kernel knows no Java packet and no Wasmtime. The edge reaches it
//! through the bounded channels of `orewyn-model`; plugins reach it through
//! the [`PluginInstance`] trait
//! ([ADR-0027](../../../docs/adr/ADR-0027-tick-loop-and-channels.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

// The paths that `orewyn` gives these modules stay valid inside the crate.
use crate as kernel;
use orewyn_model::{extraction, model};
use orewyn_telemetry as telemetry;

mod actions;
mod acts;
mod advancements;
mod after_moves;
mod backup;
pub(crate) mod beacons;
pub mod blocks;
mod boat;
mod body;
mod border;
pub(crate) mod changes;
mod chat;
mod chunks;
mod claims;
mod client_ops;
mod clock;
mod cluster;
pub mod combat;
mod commands;
mod component_defs;
mod config;
mod cooldowns;
mod copy_ops;
mod critical;
mod crowding;
mod crystal;
mod death;
mod difficulty;
mod drops;
mod due;
mod effects;
pub mod entities;
mod entity_acts;
pub mod entity_tracking;
mod environment;
mod event_settings;
pub mod events;
mod explosion;
mod export_ops;
mod fakes;
mod falling;
mod flight;
mod folders;
pub mod grid;
mod handles;
mod hives;
mod http;
mod hunger;
mod instance_facts;
mod inventory;
mod item_events;
mod item_flow;
mod item_slots;
mod kept;
mod lifecycle;
mod lightning;
mod links;
mod packs;
pub use packs::{CommandTags, DataSet, PACKS_SENDER, PackChange, Replaced, Reprovided, Swap};
mod liveness;
mod management;
mod maps;
mod melee;
mod nbt_data;
pub use nbt_data::NbtTarget;
mod minecart;
mod movement;
mod npcs;
mod numbered;
mod pace;
pub mod path;
mod paths;
mod pause;
mod permission_waits;
mod pipeline;
mod placed;
mod places;
mod player_settings;
mod plugin;
mod plugin_input;
mod plugin_progress;
mod presence;
mod profiler;
mod profiles;
pub mod projectiles;
mod query;
mod reads;
pub mod region;
pub mod reload;
pub mod replay;
mod replies;
mod rest;
mod routes;
pub use rest::RestChange;
mod riding;
mod rules;
mod runner;
mod save_health;
mod saved_now;
mod saved_ops;
mod saving;
mod scoreboard;
mod sensors;
pub mod shoulders;
pub mod sim;
mod sim_carts;
mod slot;
mod spawners;
mod spectate;
mod split;
pub use split::bench::MobWorlds;
mod spread;
mod statistics;
mod stats;
mod step_times;
mod store;
pub(crate) mod structure_blocks;
mod targets;
pub(crate) mod testing;
mod tick;
mod ticking;
mod ticks;
mod tracking;
mod trap_pause;
mod traps;
mod vehicle;
mod vibrations;
mod virtual_screens;
mod weather;
mod world_events;
mod world_settings;
mod world_values;
mod worlds;
mod writes;

pub mod players;
mod portals;
mod pregen;
pub use portals::Links as PortalLinks;

/// The sender of the message that carries a database reply to a copy. No
/// world has this name: the namespace `host` is not a plugin's.
pub const DATABASE_SENDER: &str = "host:database";

/// The sender of the message that carries the answer of a structure search.
pub const STRUCTURES_SENDER: &str = "host:structures";
/// The sender of the answers of `locate-biome` and `locate-point` of `host:blocks`.
pub const NEAREST_SENDER: &str = "host:blocks/located";
/// The sender of the answers of `host:paths`.
pub const PATHS_SENDER: &str = "host:paths";
/// The sender of the answers of `host:sensors`.
pub const SENSORS_SENDER: &str = "host:sensors";
/// The sender of what listeners of `host:vibrations` hear.
pub const VIBRATIONS_SENDER: &str = "host:vibrations";

/// The sender of the message that carries a rendered picture.
pub const IMAGES_SENDER: &str = "host:images";

/// The sender of the message that carries the result of a job to the copy that started it.
pub const JOBS_SENDER: &str = "host:jobs";
/// The sender of the answers of cluster calls.
pub const CLUSTER_SENDER: &str = "host:cluster";
/// The sender of the one message that a job copy gets: its input.
pub const JOB_INPUT_SENDER: &str = "host:jobs/run";
/// The event that a job copy raises with its result.
pub const JOB_DONE_EVENT: &str = "host:jobs/done";

/// The sender of the message that carries a profile to a copy.
pub const PROFILES_SENDER: &str = "host:profiles";

/// The sender of the message that carries what came of an HTTP request.
pub const FETCH_SENDER: &str = "host:http/send";

/// The sender of the message that carries an HTTP request to a plugin.
pub const HTTP_SENDER: &str = "host:http";
/// The sender of the message that says which files of a plugin's folder changed.
pub const SETTINGS_SENDER: &str = "host:settings";

/// The permission of a plugin that serves HTTP.
pub const HTTP_PERMISSION: &str = "host:http/serve";

pub use worlds::{Awaited, Job, Lists, PointSearch, Reading, Scene, Searchable, Seen, Sent};

pub use blocks::causes::{AskedTick, Deed};
pub use chunks::{
    ActiveChunks, ChunkWorld, CopyRequest, ExportFormat, ExportJob, Exporter, Near, Providers,
    Record, Region, Report, SavedWorlds, Settings, Template, TemplateWorlds, WorldChunks,
    storage_key, valid_saved_id,
};
pub use claims::{
    Answer, Answered, Brewed, Charted, ClaimedBlocks, ClickAt, ContainerChoice, CraftAnswer,
    Doused, Footstep, Gift, HeldCall, Lent, Level, NaturalSpawn, Nearby, Offered, Question,
    Reaction, Reforged, Reground, Smelted, Strike, StrikeOutcome, Travelling, WeatherColumn,
    side_of,
};
pub use commands::{AskKind, Asked, CommandEnv, Connections, Success, game_commands};
pub use config::KernelConfig;
pub use entities::EntityDeed;
pub use entities::tags::{LONGEST as LONGEST_TAG, is_word as is_tag_word};
pub use entities::{Act, EntityOp, LeashAct, Origin, walker};
pub use event_settings::EventSettings;
pub use handles::{SharedHandles, Target};
pub use inventory::{FillTarget, craft_grid};
pub use lifecycle::{ENTERED, LEFT};
pub use liveness::{Life, Liveness};
pub use orewyn_contracts::contracts::Registry;
pub use pace::Pace;
pub use placed::PlacedEdit;
pub use player_settings::PlayerSettings;
pub use plugin::{
    ColumnInput, Command, HostMessage, PluginFault, PluginInstance, QueryInput, TickInput,
    TickOutput, TrapSignal, WorldEvent, WriteColumn,
};
pub use projectiles::is_projectile;
pub use query::{QueryState, matching_rows, pack_column};
pub use runner::{Kernel, KernelParts, Recording};
pub use save_health::SaveStats;
pub use slot::port::{PluginAnswer, PluginCall};
pub use slot::{PluginSlot, deliver::deliver_mobs};
pub use stats::{Gauges, KernelStats, PluginTime};
pub use step_times::StepTimes;
pub use store::{ComponentArray, ComponentView, EntityId, Store, StoreError};
pub use tick::pool::{Pool, spawn_thread};
pub use tick::{JOIN, LOGIN, PING};
pub use ticking::{InstanceOp, StartArea, TickChange, TickSettings};
pub use worlds::permissions::Expressions;
pub use worlds::{
    BoxMove, Catalog, ClientOp, ClientRow, DataOwner, DialogIds, Edited, EntityChange, EntityKey,
    EntityView, ExportRequest, Facing, FakeChange, FolderWrite, MAX_STORED_CHUNKS, NewWorld,
    NpcChange, NpcGesture, PermissionEntries, PluginFolder, PostEffectChange, Sender, Setting,
    Shared, ViewAsk, WeatherKind, WorldLimits, WorldRow, WorldState, Worlds, check_template_path,
};
pub use worlds::{DisguiseChange, HiddenChange, HiddenSubject, Hide, Look, Sight};
pub use worlds::{IdleView, MAX_SOUNDS_PER_TICK, SoundOrigin, SoundSource, WordChange};
pub use worlds::{SeenCart, SeenCloud, SeenItem, SeenLeash, SeenLeashEnd, SeenMob, Spot};
