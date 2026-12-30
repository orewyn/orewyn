//! A plugin runs a command of level 3 or 4 only for a player who has the level and typed
//! its command.

use crate::common;

use common::inventory::Player;
use common::lists::Lists;
use common::plugins;
use common::worlds::{join, nothing_for};
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::auth::offline_uuid;

/// Runs `line`, which must not make Cat an operator.
async fn refused(player: &mut Player, line: &str, made: &str) {
    player.client.command(line).await.unwrap();
    let told = player.synced().await.join("\n");
    assert!(!told.contains(made), "{told}");
    let wrong = |s: &Seen| matches!(s, Seen::Message(m) if m.contains(made));
    nothing_for(&mut player.client, 500, wrong).await;
}

#[tokio::test]
async fn a_plugin_runs_a_level_3_command_only_for_a_sender_who_may() {
    let lists = Lists::new("values-levels");
    let op = |who: &str, level: u8| {
        let id = offline_uuid(who);
        format!(r#"{{"uuid":"{id}","name":"{who}","level":{level}}}"#)
    };
    lists.write("ops.json", &format!("[{},{}]", op("Ann", 4), op("Dan", 2)));
    let dir = plugins::package_of("orewyn_test_command_values");
    let instance = plugins::start(&dir, &lists.toml()).await;
    let joined = async |name| Player::new(join(&instance, name).await.0);
    let (mut ann, mut bob) = (joined("Ann").await, joined("Bob").await);
    let (mut dan, _cat) = (joined("Dan").await, joined("Cat").await);
    let (ann, bob, dan) = (&mut ann, &mut bob, &mut dan);
    for player in [&mut *ann, &mut *bob, &mut *dan] {
        player.wait(300).await;
    }
    let made = "Made Cat a server operator";

    // Neither a player of level 0 nor an operator of level 2 gets the level that the plugin
    // asks for, not even with the source of an operator who typed the command before.
    refused(bob, "boost op Cat", made).await;
    refused(dan, "boost op Cat", made).await;
    ann.client.command("keep").await.unwrap();
    ann.synced().await;
    refused(bob, "replay op Cat", made).await;
    let ops = std::fs::read_to_string(lists.path("ops.json")).unwrap();
    assert!(!ops.contains("Cat"), "{ops}");
    // An operator of level 4 does.
    ann.client.command("boost op Cat").await.unwrap();
    ann.until_said(|_, said| said.iter().any(|m| m.contains(made)))
        .await;
    instance.shutdown().await;
}
