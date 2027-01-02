//! The integration tests of `orewyn-sdk-test`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod actions;
mod arena;
mod bows;
mod causes;
mod common;
mod data_packs;
mod database;
mod dimensions;
mod every_tick;
mod faults;
mod images;
mod maps;
mod paths;
mod players;
mod rays;
mod rejoin;
mod scenarios;
mod screens;
mod sensors;
mod timers;
mod timing;
mod vanilla_data;
mod world_events;
