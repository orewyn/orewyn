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

mod families;
mod functions;
mod waiting;

/// The plugin that sets permissions and the one whose permissions they are: `test:warp` of
/// `/warp`, and `test:command.kit.give` of `/kit give`, both of level 2.
async fn start(name: &str) -> (Lists, Dir, Instance) {
    start_with(name, "").await
}

/// [`start`] with more of a config, after the worlds.
async fn start_with(name: &str, config: &str) -> (Lists, Dir, Instance) {
    let lists = Lists::new(name);
    let spam = "command-spam-threshold-seconds = 1000\n";
    let toml = format!("{}{spam}{TWO_WORLDS}{config}", lists.toml());
    let packages = common::packages::packages_of(&["orewyn_test_permits", "orewyn_test_clients"]);
    let dir = common::clients::only_in(packages, "test:commands");
    let instance = common::plugins::start(&dir, &toml).await;
    (lists, dir, instance)
}

pub(crate) async fn said(client: &mut TestClient, line: &str, wanted: &str) {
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

    // `test:*` would take `/as-me` too.
    let denied = "test:warp test:command.kit.*";
    said(
        &mut ann,
        &format!("forbid Ann {denied}"),
        &format!("set {denied}"),
    )
    .await;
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

#[tokio::test]
async fn a_command_that_everyone_may_run_and_a_built_in_one_have_permissions() {
    let (_lists, _dir, instance) = start("every").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    assert!(may(&bob, "hello") && may(&bob, "stash <item>") && may(&bob, "help"));
    assert!(!may(&bob, "stash <item> <count>") && may(&ann, "stash <item> <count>"));
    assert!(!may(&bob, "seed"));
    said(&mut bob, "stash coal", "stashed coal").await;

    let denied = "test:command.hello test:command.stash orewyn:command.help";
    said(
        &mut ann,
        &format!("forbid Bob {denied}"),
        &format!("set {denied}"),
    )
    .await;
    // Its alias goes with a command.
    let gone = |c: &TestClient| {
        !["hello", "stash", "hoard", "help"]
            .iter()
            .any(|n| may(c, n))
    };
    until_client(&mut bob, gone).await;
    said(&mut bob, "hello", "Unknown or incomplete command: hello").await;
    said(
        &mut bob,
        "hoard coal",
        "Unknown or incomplete command: hoard",
    )
    .await;

    said(
        &mut ann,
        "permit Bob orewyn:command.seed",
        "set orewyn:command.seed",
    )
    .await;
    until_client(&mut bob, |c| may(c, "seed") && may(c, "hello")).await;
    said(&mut bob, "may orewyn:command.seed", "may true").await;

    // An operator too, with every name of a built-in command.
    said(
        &mut ann,
        "forbid Ann orewyn:command.teleport",
        "set orewyn:command.teleport",
    )
    .await;
    until_client(&mut ann, |c| !may(c, "teleport") && !may(c, "tp")).await;
    assert!(may(&ann, "gamemode"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_permission_without_a_level_is_for_nobody_until_allowed() {
    let (_lists, _dir, instance) = start("no-level").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    // Ann is an operator.
    assert!(!may(&ann, "shout") && !may(&bob, "shout"));
    said(&mut ann, "may test:muted", "may false").await;
    said(&mut ann, "shout", "Unknown or incomplete command: shout").await;

    said(&mut ann, "permit Bob test:shout", "set test:shout").await;
    until_client(&mut bob, |c| may(c, "shout")).await;
    said(&mut bob, "shout", "shouted").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_console_has_a_permission_that_no_level_has() {
    let taken = "[commands.permissions]\n\"test:command.permit\" = false\n";
    let (_lists, _dir, instance) = start_with("console", taken).await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    // Ann is an operator.
    said(
        &mut ann,
        "permit Bob test:shout",
        "Unknown or incomplete command: permit",
    )
    .await;

    instance.command("permit Bob test:shout");
    until_client(&mut bob, |c| may(c, "shout")).await;
    said(&mut bob, "shout", "shouted").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_lists_the_permissions_that_there_are() {
    let levels = "[commands.permissions]\n\"test:muted\" = 3\n\"test:command.kit.give\" = false\n";
    let (_lists, _dir, instance) = start_with("listed", levels).await;
    let (mut ann, _bob) = ann_and_bob(&instance).await;
    for (name, row) in [
        ("test:shout", "test:permits level none: Shout to everyone"),
        // The config gives a level and takes one away.
        ("test:muted", "test:permits level 3: "),
        ("test:command.kit.give", "test:commands level none: "),
        (
            "test:command.stash",
            "test:permits level 2: A way for everyone and a way for operators with the same words.",
        ),
        (
            "orewyn:selector",
            "orewyn level 2: Use selectors such as @a in commands",
        ),
        (
            "orewyn:command.seed",
            "orewyn level 2: Shows the seed of the world",
        ),
        ("test:nothing", "test:nothing is not listed"),
    ] {
        said(&mut ann, &format!("listed {name}"), row).await;
    }
    // Ann is an operator of level 4.
    assert!(!may(&ann, "kit give"));
    said(&mut ann, "may test:muted", "may true").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_config_sets_the_level_of_any_command() {
    let levels = "[commands.permissions]\n\"orewyn:command.seed\" = 0\n\
         \"orewyn:command.me\" = 2\n\"test:command.hello\" = 2\n";
    let (_lists, _dir, instance) = start_with("levels", levels).await;
    let (ann, mut bob) = ann_and_bob(&instance).await;
    assert!(may(&bob, "seed") && !may(&bob, "me ") && !may(&bob, "hello"));
    assert!(may(&ann, "me ") && may(&ann, "hello"));
    said(&mut bob, "may orewyn:command.seed", "may true").await;
    said(&mut bob, "may orewyn:command.me", "may false").await;
    instance.shutdown().await;
}
