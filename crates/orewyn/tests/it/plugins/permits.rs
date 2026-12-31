//! `host:permissions`: what a plugin allows and denies to a player decides which commands the
//! player sees and runs, and what other plugins hear (`cargo xtask plugins` builds the plugin).

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::commands::ann_and_bob;
use crate::commands::replies::reply;
use crate::common;
use common::answers::until_client;
use common::lists::{Lists, may};
use common::plugins::Dir;
use common::worlds::{TWO_WORLDS, message};

mod waiting;

/// The plugin that sets permissions and the one whose permissions they are: `test:warp` of
/// `/warp`, and `test:command.kit.give` of `/kit give`, both of level 2.
async fn start(name: &str) -> (Lists, Dir, Instance) {
    let lists = Lists::new(name);
    let spam = "command-spam-threshold-seconds = 1000\n";
    let toml = format!("{}{spam}{TWO_WORLDS}", lists.toml());
    let packages = common::packages::packages_of(&["orewyn_test_permits", "orewyn_test_clients"]);
    let dir = common::clients::only_in(packages, "test:commands");
    let instance = common::plugins::start(&dir, &toml).await;
    (lists, dir, instance)
}

async fn said(client: &mut TestClient, line: &str, wanted: &str) {
    assert_eq!(reply(client, line).await, [message(wanted)], "{line}");
}

#[tokio::test]
async fn a_plugin_allows_a_command_to_a_player_who_is_no_operator() {
    let (_lists, _dir, instance) = start("permit").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    until_client(&mut bob, |c| may(c, "gamemode") || may(c, "hello")).await;
    assert!(!may(&bob, "warp"));
    said(&mut bob, "may test:warp", "may false").await;

    said(&mut ann, "permit Bob test:warp", "set test:warp").await;
    until_client(&mut bob, |c| may(c, "warp")).await;
    assert!(!may(&bob, "kit give"));
    said(&mut bob, "warp red", "warp red").await;
    said(&mut bob, "as-me warp blue", "warp blue").await;
    said(&mut bob, "may test:warp", "may true").await;
    // Another plugin asks too.
    said(&mut bob, "hello", "hello true").await;

    said(&mut ann, "permit Bob nothing", "set nothing").await;
    until_client(&mut bob, |c| !may(c, "warp")).await;
    said(&mut bob, "hello", "hello false").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_denied_operator_has_no_way_round_it() {
    let (_lists, _dir, instance) = start("forbid").await;
    let (mut ann, _bob) = ann_and_bob(&instance).await;
    until_client(&mut ann, |c| may(c, "warp")).await;
    assert!(may(&ann, "warp") && may(&ann, "kit give"));

    said(&mut ann, "forbid Ann test:*", "set test:*").await;
    until_client(&mut ann, |c| !may(c, "warp") && !may(c, "kit give")).await;
    assert!(may(&ann, "gamemode"));
    let unknown = "Unknown or incomplete command: warp";
    said(&mut ann, "warp red", unknown).await;
    said(&mut ann, "as-me warp red", unknown).await;
    said(&mut ann, "may test:warp", "may false").await;

    // Standard input is no player.
    instance.command("forbid Ann nothing");
    until_client(&mut ann, |c| may(c, "warp")).await;
    said(&mut ann, "warp red", "warp red").await;
    instance.shutdown().await;
}
