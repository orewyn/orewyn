//! Shared setup: an instance on a free local port.

#![allow(
    dead_code,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use std::sync::Arc;

use crate::common::clock::count_ticks;
use orewyn::clock::{Clock, SystemClock};
use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};

/// Where an instance of [`start`] keeps its user cache, unless its TOML names a
/// file. The default is relative, so it would land in the checkout.
pub fn user_cache() -> String {
    let dir = env!("CARGO_TARGET_TMPDIR");
    format!("{dir}/usercache-{}.json", std::process::id())
}

/// Starts an instance on 127.0.0.1 with a free port and the given TOML
/// on top of the defaults.
pub async fn start(toml: &str) -> Instance {
    // Boxed, so that the futures of the tests stay small.
    Box::pin(start_on(toml, Arc::new(SystemClock))).await
}

/// Like [`start`], for an instance that reads the time from `clock`.
pub async fn start_on(toml: &str, clock: Arc<dyn Clock>) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let mut text = format!("bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n{toml}");
    if !toml.contains("user-cache-file") {
        text.insert_str(0, &format!("user-cache-file = {:?}\n", user_cache()));
    }
    if !text.contains("[worlds.\"") {
        // The default world is vanilla; these tests want the void.
        text.push_str("\n[worlds.\"orewyn:world\"]\n");
    }
    let config = clock::fast(Config::from_toml(&text).expect("test config is valid"));
    let recording = replays::capture(&config, &text, &config.plugins.dir, false);
    let providers = WorldProviders::default();
    Instance::start_on(&config, Vec::new(), Some(recording), &providers, clock)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

pub mod answers;
pub mod barrier;
pub mod beds;
pub mod building;
pub mod chunk_views;
pub mod clicks;
pub mod clients;
pub mod clock;
pub mod craters;
pub mod dimensions;
pub mod edit;
pub mod farm;
pub mod fights;
pub mod flat;
pub mod folders;
pub mod holds;
pub mod inventory;
pub mod lists;
pub mod logs;
pub mod management;
pub mod manifests;
pub mod mobs;
pub mod movement;
pub mod natives;
pub mod packages;
pub mod plugin_config;
pub mod plugins;
pub mod portals;
pub mod ports;
pub mod provider;
pub mod rcon;
pub mod recipes;
pub mod recordings;
pub mod reference;
pub mod reload;
pub mod replays;
pub mod scene;
pub mod scene_fight;
pub mod sets;
pub mod setups;
pub mod sky;
pub mod status;
pub mod steering;
pub mod templates;
pub mod traces;
pub mod vanilla;
pub mod walking;
pub mod worlds;
