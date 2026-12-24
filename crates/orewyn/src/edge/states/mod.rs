//! One module per protocol state. Each takes its state's [`Io`] by value
//! and returns the next state's.
//!
//! [`Io`]: crate::edge::io::Io

mod abilities;
mod advancements;
pub(crate) mod block_view;
pub(crate) mod board;
mod board_commands;
mod border;
mod budget;
pub(crate) mod chat;
pub(crate) mod chunks;
mod clicks;
pub(crate) mod client_info;
mod combat;
pub(crate) mod commands;
pub(crate) mod conduct;
pub(crate) mod configuration;
pub(crate) mod control;
mod dialog;
mod dimension;
pub(crate) mod display;
mod effects;
mod entity;
pub(crate) mod environment;
mod explosion;
pub(crate) mod fakes;
mod gestures;
pub(crate) mod handshake;
mod idle;
mod inbound;
mod interact;
mod items;
mod kick;
mod links;
pub(crate) mod login;
pub(crate) mod menu;
mod npcs;
mod operator;
pub(crate) mod others;
pub(crate) mod particles;
mod pause_links;
pub(crate) mod play;
mod recipe_book;
pub(crate) mod resource_pack;
mod sounds;
mod statistics;
pub(crate) mod status;
mod status_effects;
pub(crate) mod switch;
mod time;
mod travel;
mod values;
mod wait;
mod waypoint;
mod window;
pub(crate) mod world;
