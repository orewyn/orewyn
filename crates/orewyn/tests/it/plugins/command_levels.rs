//! A plugin runs a command of level 3 or 4 only for a player who has the level and typed
//! its command.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::inventory::Player;
use common::lists::Lists;
use common::plugins;
use common::worlds::join;
use orewyn::tools::testclient::auth::offline_uuid;

async fn run(player: &mut Player, line: &str) -> String {
    player.client.command(line).await.unwrap();
    player.wait(500).await.join("\n")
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
    assert!(!run(bob, "boost op Cat").await.contains(made));
    assert!(!run(dan, "boost op Cat").await.contains(made));
    run(ann, "keep").await;
    let replayed = run(bob, "replay op Cat").await;
    assert!(!replayed.contains(made), "{replayed}");
    let ops = std::fs::read_to_string(lists.path("ops.json")).unwrap();
    assert!(!ops.contains("Cat"), "{ops}");
    // An operator of level 4 does.
    let told = run(ann, "boost op Cat").await;
    assert!(told.contains(made), "{told}");
    instance.shutdown().await;
}
