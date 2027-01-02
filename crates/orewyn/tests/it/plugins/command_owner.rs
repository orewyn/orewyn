//! Only the plugin of a command that waits adds to its answer and sets its result.

use crate::common::clock;
use std::time::Duration;

use crate::common;

use common::clients::only_in;
use common::plugins;
use common::rcon::Rcon;
use common::scene;
use common::worlds::{join, seen};

const RCON: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

#[tokio::test]
async fn another_plugin_cannot_answer_a_waiting_rcon_command() {
    let packages = plugins::packages_of(&["orewyn_test_clients", "orewyn_test_command_values"]);
    let instance = plugins::start(&only_in(packages, "test:commands"), RCON).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 500).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    // `each` of test:commands waits while `flood` of test:values runs, and `flood` names
    // every number up to 50. Only the number of its own command takes what it says.
    let answer = admin.run("each Ann flood 50").await;
    assert_eq!(answer.matches("intruder").count(), 1, "{answer}");

    // The result of `each` stays its own, not the 77 that `flood` gave every number.
    admin.run("rerun each Ann flood 50").await;
    assert_eq!(admin.run("ran").await, "Some((5, 1, true))");
    instance.shutdown().await;
}

/// Each answer is a call with a deadline of its own, so a plugin gets 64 in a tick (CWE-400).
#[tokio::test]
async fn answers_over_the_share_of_a_tick_wait_for_the_next() {
    let packages = plugins::packages_of(&["orewyn_test_clients"]);
    let instance = plugins::start(&only_in(packages, "test:commands"), RCON).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    admin.run("burst 100").await;
    clock::sleep(Duration::from_millis(500)).await;
    assert_eq!(admin.run("bursts").await, "100 answers in 2 ticks");
    instance.shutdown().await;
}

/// A plugin command that a line runs is a call with a deadline of its own, so a plugin's
/// lines make as many in a tick as `max_command_sequence_length` (CWE-400).
#[tokio::test]
async fn plugin_commands_over_the_share_of_a_tick_do_not_run() {
    let packages = scene::add(plugins::packages_of(&["orewyn_test_clients"]));
    let instance = plugins::start(&only_in(packages, "test:commands"), RCON).await;
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());

    // More than 64 run.
    admin.run("flurry 100").await;
    clock::sleep(Duration::from_millis(500)).await;
    assert_eq!(admin.run("tallied").await, "100 tallied");
    scene::gamerule(&instance, "max_command_sequence_length", 80);
    clock::ticks_pass(&instance, 2).await;
    admin.run("flurry 100").await;
    clock::sleep(Duration::from_millis(500)).await;
    assert_eq!(admin.run("tallied").await, "180 tallied");

    // The next tick has a share of its own.
    admin.run("flurry 10").await;
    clock::sleep(Duration::from_millis(500)).await;
    assert_eq!(admin.run("tallied").await, "190 tallied");

    // Nor does one line that fans out, whose replies the instance applies between its calls.
    for _ in 0..90 {
        admin.run("summon armor_stand 0 64 0").await;
    }
    admin
        .run("rerun execute as @e[type=armor_stand] run tally")
        .await;
    clock::sleep(Duration::from_millis(500)).await;
    assert_eq!(admin.run("tallied").await, "270 tallied");
    instance.shutdown().await;
}
