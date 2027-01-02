//! The environment of a data pack test holds while it runs, and no longer.

use std::path::Path;

use crate::block_based_tests::pack;
use crate::block_based_tests::screen::rest;
use crate::common;
use crate::common::scene;
use crate::test_command::{endless, operator};

use common::movement::PATIENCE;
use common::worlds::{message, messages_until, seen};
use orewyn::tools::testclient::{Seen, TestClient};

/// The messages that follow a command, without the changes of the sky.
async fn says(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    let mut got = Vec::new();
    // A busy machine answers late.
    for _ in 0..4 {
        got.extend(seen(client, 1200).await);
        got.retain(|s| matches!(s, Seen::Message(_)));
        if !got.is_empty() {
            break;
        }
    }
    got
}

/// What the world's settings are, as the commands that ask say them.
async fn settings(client: &mut TestClient) -> Vec<Vec<Seen>> {
    let mut out = Vec::new();
    for line in [
        "scene ask orewyn:world fire_damage",
        "scene ask orewyn:world random_tick_speed",
        "difficulty",
        "time query daytime",
    ] {
        out.push(says(client, line).await);
    }
    out
}

/// The test `acme:slow`, which only its ticks end, in the environment `acme:harsh`.
fn slow(folder: &Path) {
    slow_in(
        folder,
        r#"{"type":"minecraft:all_of","definitions":[
        {"type":"minecraft:game_rules","rules":
            {"minecraft:fire_damage":false,"minecraft:random_tick_speed":0}},
        {"type":"minecraft:difficulty","difficulty":"hard"},
        {"type":"minecraft:clock_time","clock":"minecraft:overworld","time":18000},
        {"type":"minecraft:weather","weather":"thunder"}]}"#,
    );
}

/// The test `acme:slow` in `environment`, written as `acme:harsh`.
fn slow_in(folder: &Path, environment: &str) {
    pack(folder, "slow", Some(&endless()));
    let data = folder.join("datapacks/tests/data/acme");
    let json = r#"{"type":"minecraft:block_based","environment":"acme:harsh",
        "structure":"acme:slow","max_ticks":200}"#;
    std::fs::write(data.join("test_instance/slow.json"), json).unwrap();
    std::fs::create_dir_all(data.join("test_environment")).unwrap();
    std::fs::write(data.join("test_environment/harsh.json"), environment).unwrap();
}

#[tokio::test]
async fn an_environment_holds_while_its_test_runs() {
    let folder = tempfile::tempdir().unwrap();
    slow(folder.path());
    let (_lists, instance, mut ann) = operator("test-environment", folder.path()).await;
    scene::gamerule(&instance, "advance_time", false);
    rest(&mut ann).await;
    let before = settings(&mut ann).await;

    says(&mut ann, "test run acme:slow").await;
    let during = settings(&mut ann).await;
    for (was, is) in before.iter().zip(&during) {
        assert_ne!(was, is);
    }
    assert_eq!(during[3], [message("The time is 18000")], "{during:?}");

    says(&mut ann, "test stop").await;
    assert_eq!(settings(&mut ann).await, before);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_test_that_ends_puts_the_environment_back() {
    let folder = tempfile::tempdir().unwrap();
    slow(folder.path());
    let json = folder
        .path()
        .join("datapacks/tests/data/acme/test_instance/slow.json");
    let shorter = std::fs::read_to_string(&json).unwrap().replace("200", "20");
    std::fs::write(&json, shorter).unwrap();
    let (_lists, instance, mut ann) = operator("test-environment-end", folder.path()).await;
    scene::gamerule(&instance, "advance_time", false);
    rest(&mut ann).await;
    let before = settings(&mut ann).await;

    // A busy machine runs the 20 ticks late, so read up to the message that ends them.
    ann.command("test run acme:slow").await.unwrap();
    let failed = "[red]acme:slow failed! Didn't succeed or fail within 20 ticks";
    let got = messages_until(&mut ann, failed, PATIENCE).await;
    assert_eq!(got, ["Running 1 test(s)...", failed]);
    assert_eq!(settings(&mut ann).await, before);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_function_environment_runs_its_setup_and_teardown() {
    let folder = tempfile::tempdir().unwrap();
    slow_in(
        folder.path(),
        r#"{"type":"minecraft:function","setup":"acme:setup","teardown":"acme:teardown"}"#,
    );
    let functions = folder.path().join("datapacks/tests/data/acme/function");
    std::fs::create_dir_all(&functions).unwrap();
    for (name, speed) in [("setup", 7), ("teardown", 9)] {
        // `test stop` is refused in here, or the setup would end its own run.
        let line = format!("scene set orewyn:world gamerule random_tick_speed {speed}\ntest stop");
        std::fs::write(functions.join(format!("{name}.mcfunction")), line).unwrap();
    }
    let (_lists, instance, mut ann) = operator("test-environment-function", folder.path()).await;
    let speed = |n: u8| [message(&n.to_string())];

    says(&mut ann, "test run acme:slow").await;
    assert_eq!(
        says(&mut ann, "scene ask orewyn:world random_tick_speed").await,
        speed(7)
    );
    says(&mut ann, "test stop").await;
    assert_eq!(
        says(&mut ann, "scene ask orewyn:world random_tick_speed").await,
        speed(9)
    );
    instance.shutdown().await;
}

/// Asks until the answer is `want`: a daylight detector looks every 20 ticks.
async fn until_says(client: &mut TestClient, line: &str, want: &str) {
    let mut got = Vec::new();
    for _ in 0..10 {
        got = says(client, line).await;
        if got == [message(want)] {
            return;
        }
    }
    panic!("`{line}` never answered {want}: {got:?}");
}

#[tokio::test]
async fn a_timeline_environment_adds_the_day_timeline() {
    let folder = tempfile::tempdir().unwrap();
    slow_in(
        folder.path(),
        r#"{"type":"minecraft:timeline_attributes","timelines":["minecraft:day"]}"#,
    );
    let (_lists, instance, mut ann) = operator("test-environment-timeline", folder.path()).await;
    scene::gamerule(&instance, "advance_time", false);
    rest(&mut ann).await;
    scene::time(&instance, 18_000);
    scene::block(&instance, [5, 63, 0], "daylight_detector[inverted=true]");
    // At midnight the sky light is 4, so an inverted detector gives 11; the day timeline
    // twice over leaves 2.
    let line = "scene ask orewyn:world block 5 63 0";
    let power = |n: u8| format!("minecraft:daylight_detector[inverted=true,power={n}]");
    until_says(&mut ann, line, &power(11)).await;

    says(&mut ann, "test run acme:slow").await;
    until_says(&mut ann, line, &power(13)).await;
    says(&mut ann, "test stop").await;
    until_says(&mut ann, line, &power(11)).await;
    instance.shutdown().await;
}
