//! `pregenerate`: an area is generated with nobody there, the run goes on after a restart, and
//! its chunks are the ones that a player would have made ([ADR i0431]).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::storage::anvil::WorldFolder;
use orewyn::wire::Nbt;

use crate::common;
use common::building::{joined, start, world};
use common::logs;
use common::worlds::join;

/// The flat test world in `dir`, with its runs kept beside it.
fn config(dir: &Path) -> String {
    let runs = dir.join("pregenerate.json");
    let world = world("creative", 0.5, Some(&dir.join("world")));
    format!("pregenerate-file = {:?}\n{world}", runs.display())
}

/// Runs a console line once and waits for a line of the log with `answer` in it.
async fn answers(instance: &Instance, line: &str, answer: &str) {
    let from = logs::lines().len();
    instance.command(line);
    waits_for(from, answer).await;
}

/// Waits up to five minutes: a debug build makes vanilla terrain slowly, and more so beside
/// other tests.
async fn waits_for(from: usize, answer: &str) {
    for _ in 0..3000 {
        if logs::has_line_since(from, &[answer]) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("nothing said `{answer}`: {:#?}", logs::lines());
}

/// Waits until the run has done a chunk.
async fn some_done(instance: &Instance) {
    let from = logs::lines().len();
    for _ in 0..3000 {
        instance.command("pregenerate status");
        tokio::time::sleep(Duration::from_millis(100)).await;
        let said = logs::lines().split_off(from);
        let status = "Pregenerating orewyn:world: ";
        if said
            .iter()
            .filter_map(|l| l.split_once(status))
            .any(|(_, at)| !at.starts_with("0 of"))
        {
            return;
        }
    }
    panic!("no chunk was done: {:#?}", logs::lines());
}

/// The chunks that the save in `dir` holds, fully generated.
fn saved(dir: &Path) -> BTreeSet<(i32, i32)> {
    let mut regions = WorldFolder::new(dir.join("world"))
        .dimension("minecraft:overworld", false)
        .unwrap();
    let all = regions.chunks().unwrap();
    all.into_iter()
        .filter(|&(x, z)| {
            let chunk = regions.read_nbt(x, z).unwrap().unwrap();
            matches!(chunk.get("status"), Some(Nbt::String(s)) if s.ends_with("full"))
        })
        .collect()
}

/// The chunks from -`r` to `r`.
fn square(r: i32) -> BTreeSet<(i32, i32)> {
    (-r..=r)
        .flat_map(|x| (-r..=r).map(move |z| (x, z)))
        .collect()
}

#[tokio::test]
async fn an_area_is_generated_saved_and_refused_twice() {
    let dir = tempfile::tempdir().unwrap();
    let instance = start(&config(dir.path()), "stone").await;
    answers(&instance, "pregenerate status", "is not being pregenerated").await;
    answers(&instance, "pregenerate pause", "is not being pregenerated").await;
    answers(
        &instance,
        "pregenerate start 640 0 0",
        "Pregenerating 6561 chunks of orewyn:world",
    )
    .await;
    answers(&instance, "pregenerate start 16", "cancel that run first").await;
    answers(&instance, "pregenerate pause", "Paused at").await;
    answers(&instance, "pregenerate pause", "paused already").await;
    answers(&instance, "pregenerate status", "Paused pregenerating").await;
    answers(&instance, "pregenerate resume", "Resumed at").await;
    answers(&instance, "pregenerate resume", "is not paused").await;
    answers(&instance, "pregenerate cancel", "Cancelled at").await;

    let from = logs::lines().len();
    answers(
        &instance,
        "pregenerate start 64 0 0",
        "Pregenerating 81 chunks",
    )
    .await;
    // A player plays on while it runs.
    let _ann = joined(&instance, "Ann").await;
    waits_for(from, "Finished pregenerating orewyn:world: 81 of 81 chunks").await;
    instance.shutdown().await;

    assert!(saved(dir.path()).is_superset(&square(4)));
    assert!(!dir.path().join("pregenerate.json").exists());
}

#[tokio::test]
async fn a_run_goes_on_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let extra = config(dir.path());
    let instance = start(&extra, "stone").await;
    answers(
        &instance,
        "pregenerate start 480 0 0",
        "Pregenerating 3721 chunks",
    )
    .await;
    some_done(&instance).await;
    instance.shutdown().await;

    let file = std::fs::read(dir.path().join("pregenerate.json")).unwrap();
    let runs: serde_json::Value = serde_json::from_slice(&file).unwrap();
    let done = runs["orewyn:world"]["saved"].as_u64().unwrap();
    assert!((1..3721).contains(&done), "stopped half way: {done}");
    assert!(saved(dir.path()).len() as u64 >= done);

    let from = logs::lines().len();
    let instance = start(&extra, "stone").await;
    waits_for(
        from,
        "Finished pregenerating orewyn:world: 3721 of 3721 chunks",
    )
    .await;
    instance.shutdown().await;

    assert!(saved(dir.path()).is_superset(&square(30)));
    assert!(!dir.path().join("pregenerate.json").exists());
}

#[tokio::test]
async fn a_world_that_is_not_saved_is_refused() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    answers(
        &instance,
        "pregenerate start 16",
        "there is nothing to pregenerate",
    )
    .await;
    instance.shutdown().await;
}

/// A seeded vanilla overworld saved in `dir`, where nothing grows: around a player it would,
/// while the last chunks of the view are still made.
fn vanilla(dir: &Path) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         pregenerate-file = {:?}\n[tick]\nrandom-tick-speed = 0\n[worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\nseed = \"1\"\ngenerator = \"vanilla:overworld\"\n\
         storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\n\
         spawn = [0.5, 120.0, 0.5]\ngame-mode = \"spectator\"\npath = {:?}\n",
        dir.join("pregenerate.json").display(),
        dir.join("world").display()
    );
    Config::from_toml(&text).expect("test config")
}

/// The blocks and biomes of the chunks that both a run and a player make.
fn terrain(dir: &Path) -> Vec<String> {
    let mut regions = WorldFolder::new(dir.join("world"))
        .dimension("minecraft:overworld", false)
        .unwrap();
    square(1)
        .into_iter()
        .map(|(x, z)| {
            let chunk = regions.read_nbt(x, z).unwrap().unwrap();
            format!("{:?}", chunk.get("sections"))
        })
        .collect()
}

#[tokio::test]
async fn the_chunks_are_those_that_a_player_makes() {
    logs::capture();
    let (made, walked) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let instance = Instance::start(&vanilla(made.path())).await.unwrap();
    let from = logs::lines().len();
    instance.command("pregenerate start 16 0 0");
    waits_for(from, "Finished pregenerating orewyn:world: 9 of 9 chunks").await;
    instance.shutdown().await;

    let instance = Instance::start(&vanilla(walked.path())).await.unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    let seen = ann.wait_for_chunks(25, Duration::from_mins(5)).await;
    assert!(seen.unwrap(), "{:#?}", logs::lines());
    instance.shutdown().await;

    assert_eq!(terrain(made.path()), terrain(walked.path()));
}
