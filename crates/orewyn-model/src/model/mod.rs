//! Neutral types shared by the edge and the kernel.
//!
//! The edge turns Java packets into these types and these types into Java
//! packets. Nothing here knows a packet or the plugin runtime
//! ([ADR-0005](../../docs/adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod access;
mod action;
mod advancement;
pub mod appearance;
mod attribute;
pub mod backup;
pub mod board;
mod body;
mod chat;
mod chunk_bytes;
mod chunk_change;
mod client;
mod client_info;
mod cluster_said;
mod combat;
pub mod command;
mod command_block;
mod criteria;
mod dialog;
mod difficulty;
mod directory;
mod display;
mod earned;
mod effect;
mod entity;
mod environment;
mod experience;
mod fake;
mod fishing;
pub mod function;
mod gateway;
mod hash;
mod http;
mod instance_facts;
mod interaction;
pub mod item;
mod leash;
pub mod lighting;
mod link;
mod live;
mod live_world;
mod login;
mod look;
pub mod management;
pub mod map;
mod marks;
pub mod memories;
mod menu;
mod movement;
mod nbt_data;
mod npc;
pub mod operations;
pub mod packed_chunk;
pub mod particles;
pub mod permission;
mod player_data;
mod player_store;
pub use player_store::{AwayEdit, PlayerStore};
mod plugin_folder;
pub mod window;

pub use appearance::AppearanceFormat;
pub use cluster_said::{ClusterSaid, Whisper};
pub use nbt_data::{
    Applied, CommandStore, DataAction, MAX_DATA_BYTES, NbtPath, PathError, Refusal, compound,
    empty_compound, overlay, shown, storage_id, without,
};
pub use player_data::full_health;
pub use plugin_folder::{FolderChange, PluginFolder};
pub mod health;
mod identifier;
mod jigsaw_block;
mod live_tags;
mod png;
pub mod pregen;
mod profile;
mod recorded;
mod refused;
mod region;
mod registries;
mod reply;
mod resource_pack;
mod ride;
pub mod rules;
pub mod saving;
pub mod scoreboard;
mod screen;
mod screens;
pub mod selector;
mod setting;
mod sign;
mod sound;
mod spawns;
mod spectate;
pub mod statistics;
mod status;
mod status_effect;
mod structure_block;
mod switching;
mod tab;
mod team;
mod testing;
mod text;
pub mod tickets;
pub mod time;
mod title;
mod tracking;
mod travel;
pub mod values;
mod waypoint;
mod weather;
mod world;
mod world_info;
mod world_set;
pub mod world_storage;
pub mod world_upgrade;
pub use action::{Acted, ClientAction, CommandSuggest, CreativeItem, CustomClick, SignCommand};
pub use advancement::{
    AdvancementCommand, AdvancementDisplay, AdvancementFrame, AdvancementNode, AdvancementScreen,
    BlockDeed, Deed, DeedBlock, DeedBlow, DeedEntity, DeedItem, DeedVehicle, Doer, Handover,
    ToldDeed, Whereabouts,
};
pub use attribute::{
    ATTRIBUTES, AttributeKind, AttributesRead, SavedAttribute, loaded_attributes, saved_attributes,
};
pub use body::{BodyChange, MAX_VELOCITY, Modifiers, Vitals};
pub use chat::{
    ChatForm, ChatKind, ChatLine, ChatMessage, ChatSender, CommandLine, CommandMessage, SignedChat,
};
pub use chunk_change::ChunkChange;
pub use client::{Abilities, GameMode};
pub use client_info::{ClientChange, ClientInfo, HeldKeys, Steering};
pub use combat::{CombatCommand, DeathMessage, Hurt};
pub use command_block::{CommandBlockMode, CommandHolder, CommandSet};
pub use criteria::AdvancementCriteria;
pub use dialog::{
    AfterAction, ButtonAction, DIALOG_BODY, DIALOG_BUTTONS, DIALOG_BYTES, DIALOG_COMMAND,
    DIALOG_COPY, DIALOG_DEPTH, DIALOG_HEIGHT, DIALOG_INPUTS, DIALOG_KEY, DIALOG_LINES, DIALOG_LINK,
    DIALOG_NODES, DIALOG_OPTIONS, DIALOG_TEXT, DIALOG_URL, Dialog, DialogAnswer, DialogBody,
    DialogButton, DialogInput, DialogKind, DialogValue, InputKind, Multiline,
};
pub use difficulty::Difficulty;
pub use directory::{Directory, Fetcher, Lookup, ProfileSource, Who, valid_name};
pub use display::DisplayFormat;
pub use display::is_display_or_interaction;
pub use earned::{
    AdvancementBook, AdvancementReads, AdvancementState, Advancements, Announcement, Earned,
    ListedAdvancement, PlayerAdvancements,
};
pub use effect::WorldEffect;
pub use entity::{
    EntitySpawn, EntityUpdate, Metadata, MetadataValue, Moved, Pose, VariantRegistry,
    changed_looks, pack_degrees, stored_flag,
};
pub use environment::{EnvironmentChange, PlayerBorder, PlayerTime, Weather};
pub use experience::{Experience, points_for_next_level};
pub use fake::{Fake, FakeBlocks, FakeSign, SignSide};
pub use fishing::{Baited, FishingLine};
pub use gateway::{GatewayData, GatewayFormat};
pub use hash::{StableHasher, hash_bytes};
pub use http::{HttpAnswer, HttpCall};
pub use identifier::{full_id, is_identifier};
pub use instance_facts::InstanceFacts;
pub use interaction::{
    Dig, DigStage, Face, Hand, Payload, SwingAnimation, SwingKind, UseItem, UseOnBlock,
};
pub use jigsaw_block::{JigsawBlockFormat, JigsawScreen, JigsawSettings};
pub use leash::LeashHolder;
#[cfg(feature = "instance")]
pub use link::COMMAND_QUEUE;
pub use link::Meter;
pub use link::{
    EdgeEvent, EdgeEvents, EdgeLink, LoginEvent, StatusEvent, edge_channel, edge_channel_on,
};
pub use live::LiveSettings;
pub use live_tags::{LiveTags, Tags};
pub use login::{LoginDecision, LoginRequest};
pub use look::{EntityLook, Hooked};
pub use management::{
    BanEdit, BanRecord, IpBanEdit, IpBanRecord, Kick, ListCall, ManagedPlayer, ManagementCall,
    ManagementReply, Message, Notice, OperatorEdit, OperatorRecord, PlayerRef, PluginState,
    PluginStatus, PregenerationArea, PregenerationCall, RuleData, RuleState, SystemMessage,
};
pub use marks::{SCRIPT_BARRIER, marked_tick, tick_mark};
pub use menu::{
    MENU_ROWS, MENU_TEXT, Menu, MenuClick, MenuId, MenuItem, MenuScreen, MenuText, MenuTrade,
    OpenSlots, Station, TradeMenu, Trader,
};
pub use movement::{Movement, ViewTurn};
pub use npc::{Disguise, Npc, NpcForm, NpcLook, SignedSkin};
pub use player_data::{
    BlockPlace, RespawnPoint, RootVehicle, SavedExposure, SavedFood, SavedItems, SavedPlayer,
    Shoulders,
};
pub use png::{PngError, check_png_64x64};
pub use profile::{ConnectionInfo, PlayerProfile};
pub use recorded::{ChunkJobs, Fed, Input};
pub use refused::{AnswerRefused, RefusedScreen};
pub use region::{RegionKey, SECTION_BLOCKS, Section};
pub use registries::{NetworkData, RegistryReport, RegistrySync, Tag};
pub use reply::HostReply;
pub use resource_pack::{PACKS_PER_PLUGIN, PackAnswer, PackCommand, PackOffer, PackState};
pub use ride::{DismountReason, Ride, VehicleMove};
pub use screen::{ContainerCraft, ContainerDrag, OpenedContainer};
pub use screens::{BOOK_PAGES, BlockScreen, BookView, SignAnswer};
pub use setting::{Setting, SettingName};
pub use sign::{
    SignClick, SignClicks, SignEdit, SignFace, SignFormat, SignLines, SignState, SignSubmit,
};
pub use sound::{MAX_SOUND_NAME, NamedSound, SoundCategory, SoundFrom, is_sound_name};
pub use spawns::Spawns;
pub use spectate::SpectateEndReason;
pub use status::{SampleEntry, StatusDecision, StatusRequest, StatusView};
pub use status_effect::{
    AttributeModifier, AttributeState, Effect, EffectChange, EffectCommand, EffectInstance,
    Effects, INFINITE, Operation,
};
pub use structure_block::{
    MAX_RIDER_DEPTH, SchematicEntity, StructureBlockFormat, StructureButton, StructureMode,
    StructureSettings, StructureSubmit, StructureThing, each_rider, plain_id_part, structure_id,
};
pub use switching::{SwitchRequest, Transition};
pub use tab::{ListedPlayer, SkinProperty, TabEntry, TabListing, is_player_name};
pub use team::{Outline, TEAM_COLORS, team_color_index};
pub use testing::{
    GameTests, MAX_STRUCTURE_SIDE, Structure, StructureBlock, StructureEntity, TestAction,
    TestBlockMode, TestCondition, TestDefinition, TestDescription, TestFormat, TestInstance,
    TestProgress, TestWeather,
};
pub use text::{
    Click, Content, DataSource, Extra, Filled, Hover, KnownItem, MAX_PAGE, MessageClick,
    PluginClick, Reader, Shown, Span, Style, Text, fill,
};
pub use title::TitlePart;
pub use tracking::{EffectLook, EquipmentSlot, Equipped, Stance, Tracked};
pub use travel::{MAX_COOKIE, Travel};
pub use waypoint::{
    DEFAULT_WAYPOINT_STYLE, PlayerWaypoint, WaypointChange, WaypointIcon, WaypointOp,
    WaypointTarget,
};
pub use weather::WeatherShown;
pub use world::PlayerCommand;
pub use world_info::WorldInfo;
pub use world_set::WorldSet;
