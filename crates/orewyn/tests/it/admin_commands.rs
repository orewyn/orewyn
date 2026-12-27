//! `save-all`, `save-off`, `save-on`, `setidletimeout` and `defaultgamemode`, as RCON, the
//! management protocol and clients see them.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;
use serde_json::json;

use crate::common;
use crate::world_settings::{CREATIVE, get, joined, started};
use common::lists::Lists;
use common::management::connect;
use common::rcon::Rcon;
use common::worlds::seen;

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

async fn admin(instance: &Instance) -> Rcon {
    let mut rcon = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(rcon.login("eight888").await.unwrap());
    rcon
}

#[tokio::test]
async fn save_off_stops_saving_and_save_all_still_writes_the_world() {
    let lists = Lists::new("admin-save");
    let store = lists.path("world");
    let world = format!("storage = \"vanilla:anvil\"\npath = {store:?}");
    let keys = format!("gamemode = \"creative\"\n{}{RCON}", lists.toml());
    let (instance, addr) = started(&keys, &world).await;
    let mut management = connect(addr).await;
    let mut rcon = admin(&instance).await;

    let off = rcon.run("save-off").await;
    assert_eq!(off, "Automatic saving is now disabled");
    assert_eq!(rcon.run("save-off").await, "Saving is already turned off");
    assert_eq!(get(&mut management, "autosave").await, json!(false));
    let (_ann, _) = joined(&instance, "Ann").await;
    // Two save intervals.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let region = Path::new(&store).join("dimensions/minecraft/overworld/region/r.0.0.mca");
    assert!(!region.exists(), "saved while saving was off");

    // The answer comes once the files are written.
    let saved = "Saving the game (this may take a moment!)\nSaved the game";
    assert_eq!(rcon.run("save-all flush").await, saved);
    assert!(region.exists());

    assert_eq!(rcon.run("save-on").await, "Automatic saving is now enabled");
    assert_eq!(rcon.run("save-on").await, "Saving is already turned on");
    assert_eq!(get(&mut management, "autosave").await, json!(true));
    instance.shutdown().await;
}

#[tokio::test]
async fn setidletimeout_sets_the_minutes_that_the_management_protocol_reads() {
    let lists = Lists::new("admin-idle");
    let keys = format!("{}{RCON}", lists.toml());
    let (instance, addr) = started(&keys, "").await;
    let mut management = connect(addr).await;
    let mut rcon = admin(&instance).await;

    let set = rcon.run("setidletimeout 5").await;
    assert_eq!(set, "The player idle timeout is now 5 minute(s)");
    assert_eq!(get(&mut management, "player_idle_timeout").await, json!(5));
    let off = rcon.run("setidletimeout 0").await;
    assert_eq!(off, "The player idle timeout is now disabled");
    assert_eq!(get(&mut management, "player_idle_timeout").await, json!(0));
    instance.shutdown().await;
}

/// Ann is online while `defaultgamemode creative` runs, and Bob joins after it.
/// Returns whether Ann was switched and the mode that Bob joins in.
async fn default_creative(force: bool) -> (bool, u8) {
    let lists = Lists::new(&format!("admin-mode-{force}"));
    let keys = format!("force-gamemode = {force}\n{}{RCON}", lists.toml());
    let (instance, _) = started(&keys, "").await;
    let (mut ann, mode) = joined(&instance, "Ann").await;
    assert_ne!(mode, CREATIVE);
    let answer = admin(&instance).await.run("defaultgamemode creative").await;
    assert_eq!(answer, "The default game mode is now Creative Mode");
    let switched = seen(&mut ann, 800)
        .await
        .iter()
        .any(|s| matches!(s, Seen::GameMode(CREATIVE)));
    let (_bob, bob) = joined(&instance, "Bob").await;
    instance.shutdown().await;
    (switched, bob)
}

#[tokio::test]
async fn defaultgamemode_is_the_mode_of_who_joins_next() {
    assert_eq!(default_creative(false).await, (false, CREATIVE));
}

#[tokio::test]
async fn defaultgamemode_is_kept_over_a_restart() {
    let lists = Lists::new("admin-mode-restart");
    let store = lists.path("world");
    let world = format!("storage = \"vanilla:anvil\"\npath = {store:?}");
    let keys = format!("{}{RCON}", lists.toml());
    let (instance, _) = started(&keys, &world).await;
    admin(&instance).await.run("defaultgamemode creative").await;
    instance.shutdown().await;

    let (instance, _) = started(&keys, &world).await;
    let (_bob, mode) = joined(&instance, "Bob").await;
    assert_eq!(mode, CREATIVE);
    instance.shutdown().await;
}

#[tokio::test]
async fn defaultgamemode_switches_the_players_online_with_force_gamemode() {
    assert_eq!(default_creative(true).await, (true, CREATIVE));
}
