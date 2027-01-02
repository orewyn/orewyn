//! A player who joins runs no command until the permission plugin has answered about them, also
//! while it traps or says nothing (issue #3531).

use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use super::said;
use crate::commands::ann_and_bob;
use crate::common;
use common::answers::{until_client, up_to_now};
use common::lists::{Lists, may};
use common::plugins::Dir;
use common::worlds::{TWO_WORLDS, join};
use common::{clock, logs, reload};

const GATE: &str = "test:gate";
const UNKNOWN: &str = "Unknown or incomplete command: warp";

/// The gate and the plugin of `/warp`, `/kit give` and `/hello`, with Ann an operator.
fn packages(lists: &Lists) -> (Dir, String) {
    let spam = "command-spam-threshold-seconds = 1000\n";
    let toml = format!("{}{spam}{TWO_WORLDS}", lists.toml());
    let packages = common::packages::packages_of(&["orewyn_test_gate", "orewyn_test_clients"]);
    (common::clients::only_in(packages, "test:commands"), toml)
}

async fn joined(instance: &Instance, name: &str) -> TestClient {
    join(instance, name).await.0
}

/// Whether the player sees none of the commands, also none that everybody may run.
fn waits(player: &TestClient) -> bool {
    ["warp", "kit", "gamemode", "hello"]
        .iter()
        .all(|command| !may(player, command))
}

#[tokio::test]
async fn who_the_plugin_traps_or_says_nothing_about_runs_no_command() {
    logs::capture();
    let lists = Lists::new("waits");
    let (dir, toml) = packages(&lists);
    let dir = scene::add(dir);
    let instance = common::plugins::start(&dir, &toml).await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    until_client(&mut ann, |c| may(c, "warp") && !may(c, "kit give")).await;
    until_client(&mut bob, |c| may(c, "warp")).await;

    let mut trapped = joined(&instance, "Trap").await;
    let mut unheard = joined(&instance, "Mute").await;
    for player in [&mut trapped, &mut unheard] {
        said(player, "warp red", UNKNOWN).await;
        assert!(waits(player), "{:?}", player.command_tree());
    }
    // An alert names the plugin once the wait is long.
    let alert = ["ERROR", "orewyn::alert", GATE, "does not set permissions"];
    let deadline = clock::now() + Duration::from_mins(1);
    while !logs::has_line(&alert) {
        assert!(clock::now() < deadline, "{:#?}", logs::lines());
        // The others are read too, so that they answer their keep-alives.
        for player in [&mut ann, &mut bob, &mut trapped, &mut unheard] {
            player.seen_for(Duration::from_millis(100)).await.unwrap();
        }
    }
    // What was set stays, the plugin is not paused, and the console needs no permission.
    said(&mut bob, "warp red", "warp red").await;
    assert!(may(&ann, "gamemode") && !may(&ann, "kit give"));
    assert!(instance.kernel_stats().pauses().is_empty());
    up_to_now(&instance, &mut ann).await;
    assert!(waits(&trapped) && waits(&unheard));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_waits_gets_permissions_once_the_plugin_answers() {
    let lists = Lists::new("answers-later");
    let (dir, toml) = packages(&lists);
    let instance = common::plugins::start(&dir, &toml).await;
    let mut late = joined(&instance, "Late").await;
    said(&mut late, "warp red", UNKNOWN).await;
    assert!(waits(&late), "{:?}", late.command_tree());
    let _key = joined(&instance, "Key").await;
    until_client(&mut late, |c| may(c, "hello")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn taking_the_plugin_away_gives_the_operator_levels_back() {
    logs::capture();
    let lists = Lists::new("taken-away");
    let (dir, toml) = packages(&lists);
    let mut running = reload::start(dir, &format!("{toml}{}", reload::FAST)).await;
    let (mut ann, mut bob) = ann_and_bob(&running.instance).await;
    until_client(&mut ann, |c| may(c, "warp") && !may(c, "kit give")).await;
    until_client(&mut bob, |c| may(c, "warp")).await;
    let mut trapped = joined(&running.instance, "Trap").await;
    said(&mut trapped, "warp red", UNKNOWN).await;
    assert!(waits(&trapped));

    let from = logs::lines().len();
    running.dir = running.dir.toggle(GATE, false);
    running.save_config();
    assert!(running.reload_applied(from, GATE).await);
    until_client(&mut ann, |c| may(c, "kit give")).await;
    until_client(&mut bob, |c| !may(c, "warp")).await;
    until_client(&mut trapped, |c| may(c, "hello")).await;
    running.shutdown().await;
}

#[tokio::test]
async fn the_start_stops_when_the_permission_plugin_lacks_an_approval() {
    let lists = Lists::new("unapproved");
    let (dir, toml) = packages(&lists);
    let dir = dir.withhold(GATE, "host:players/state");
    let started = common::plugins::try_start(&dir, &toml, Vec::new()).await;
    let error = format!("{:#}", started.err().expect("the start is refused"));
    let why = "setting permissions needs test:gate, which does not load";
    assert!(error.contains(why), "{error}");
}
