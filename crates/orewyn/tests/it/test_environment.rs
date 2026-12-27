//! The environment of a data pack test holds while it runs, and no longer.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use crate::block_based_tests::{pack, wired};
use crate::common;

use common::building::{joined, start, world};
use common::lists::Lists;
use common::worlds::{message, seen};
use orewyn::tools::testclient::{Seen, TestClient};

/// The messages that follow a command, without the changes of the sky.
async fn says(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    let mut got = seen(client, 1200).await;
    got.retain(|s| matches!(s, Seen::Message(_)));
    got
}

/// What the world's settings are, as the commands that ask say them.
async fn settings(client: &mut TestClient) -> Vec<Vec<Seen>> {
    let mut out = Vec::new();
    for line in [
        "gamerule fire_damage",
        "gamerule random_tick_speed",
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
    let mut structure = wired("log", "");
    structure.size = [3, 2, 3];
    structure.blocks.push(orewyn::model::StructureBlock {
        pos: [0, 1, 2],
        ..wired("accept", "").blocks[2].clone()
    });
    pack(folder, "slow", Some(&structure));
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
    let lists = Lists::new("test-environment");
    let extra = lists.toml() + &world("creative", 0.5, Some(folder.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    says(&mut ann, "gamerule advance_time false").await;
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
    let lists = Lists::new("test-environment-end");
    let extra = lists.toml() + &world("creative", 0.5, Some(folder.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    says(&mut ann, "gamerule advance_time false").await;
    let before = settings(&mut ann).await;

    // 20 ticks pass while the answer to the command is read.
    let got = says(&mut ann, "test run acme:slow").await;
    let failed = "[red]acme:slow failed! Didn't succeed or fail within 20 ticks";
    assert_eq!(got, [message("Running 1 test(s)..."), message(failed)]);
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
        let line = format!("gamerule random_tick_speed {speed}\ntest stop");
        std::fs::write(functions.join(format!("{name}.mcfunction")), line).unwrap();
    }
    let lists = Lists::new("test-environment-function");
    let extra = lists.toml() + &world("creative", 0.5, Some(folder.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    let speed = |n: u8| {
        [message(&format!(
            "Gamerule minecraft:random_tick_speed is currently set to: {n}"
        ))]
    };

    says(&mut ann, "test run acme:slow").await;
    assert_eq!(says(&mut ann, "gamerule random_tick_speed").await, speed(7));
    says(&mut ann, "test stop").await;
    assert_eq!(says(&mut ann, "gamerule random_tick_speed").await, speed(9));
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
    let lists = Lists::new("test-environment-timeline");
    let extra = lists.toml() + &world("creative", 0.5, Some(folder.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    says(&mut ann, "gamerule advance_time false").await;
    says(&mut ann, "time set midnight").await;
    says(&mut ann, "setblock ~5 ~ ~ daylight_detector[inverted=true]").await;
    // At midnight the sky light is 4, so an inverted detector gives 11; the day timeline
    // twice over leaves 2.
    let power = |n: u8| format!("execute if block ~5 ~ ~ daylight_detector[power={n}]");
    until_says(&mut ann, &power(11), "Test passed").await;

    says(&mut ann, "test run acme:slow").await;
    until_says(&mut ann, &power(13), "Test passed").await;
    says(&mut ann, "test stop").await;
    until_says(&mut ann, &power(11), "Test passed").await;
    instance.shutdown().await;
}
