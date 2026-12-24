//! `locate poi` answers as vanilla does on the same blocks, also after a save and a restart
//! (milestone 0.2.4). `cargo xtask locate-record` records vanilla's answers.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use serde_json::Value;

use crate::common::building::{joined, start, world};
use crate::common::lists::{Lists, run};
use crate::common::worlds::{message, seen};

fn read(file: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/locate")
        .join(file);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The three numbers at the start of a JSON array, with spaces between them.
fn at(value: &Value) -> String {
    format!("{} {} {}", value[0], value[1], value[2])
}

/// Builds the blocks of the cases, standing by each group of them.
async fn build(instance: &Instance, ann: &mut TestClient, cases: &Value) {
    let mut stands_at = [0, 0];
    for block in cases["place"].as_array().unwrap() {
        let chunk = [0, 2].map(|i| block[i].as_i64().unwrap() >> 4);
        // Chunks within a view distance of 2 of where Ann stands are loaded.
        if (0..2).any(|i| (chunk[i] - stands_at[i]).abs() > 2) {
            stands_at = chunk;
            instance.command(&format!("tp Ann {}", at(block)));
            seen(ann, 2000).await;
        }
        let state = block[3].as_str().unwrap();
        instance.command(&format!("setblock {} {state} strict", at(block)));
    }
    seen(ann, 2000).await;
}

/// The answer to a `locate`, which comes when the search is done.
async fn answer(ann: &mut TestClient, line: &str) -> String {
    ann.command(line).await.unwrap();
    loop {
        match ann.next_seen(Duration::from_secs(20)).await.unwrap() {
            Some(Seen::Message(said)) => return said,
            Some(_) => {}
            None => panic!("no answer to {line}"),
        }
    }
}

/// `said` as a player receives it: the position is green, and a click on it suggests the
/// teleport there.
fn clickable(said: &str) -> String {
    let parts = said
        .split_once('[')
        .and_then(|(before, rest)| Some((before, rest.split_once(']')?)));
    let Some((before, (position, after))) = parts else {
        return said.to_owned();
    };
    let to = position.replace(',', "");
    format!(
        "{before}[green]<suggest_command /tp @s {to}><show_text chat.coordinates.tooltip>\
         [{position}]{after}"
    )
}

/// Asks every query of the cases and compares with what vanilla said.
async fn ask(ann: &mut TestClient, cases: &Value) {
    let said = read("recording.json");
    let queries = cases["queries"].as_array().unwrap();
    assert_eq!(queries.len(), said.as_array().unwrap().len());
    let mut from = String::new();
    for (query, want) in queries.iter().zip(said.as_array().unwrap()) {
        if at(&query["from"]) != from {
            from = at(&query["from"]);
            run(ann, &format!("tp {from}")).await;
        }
        let line = format!("locate poi {}", query["type"].as_str().unwrap());
        let want = clickable(want.as_str().unwrap());
        assert_eq!(answer(ann, &line).await, want, "{from}");
    }
}

#[tokio::test]
async fn locate_poi_answers_as_vanilla_does() {
    let lists = Lists::new("locate-poi");
    let dir = tempfile::tempdir().unwrap();
    let config = format!(
        "{}{}",
        lists.toml(),
        world("creative", 0.5, Some(dir.path()))
    );
    let cases = read("cases.json");

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    build(&instance, &mut ann, &cases).await;
    ask(&mut ann, &cases).await;
    instance.shutdown().await;

    // Now the far blocks are only in the saved world.
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ask(&mut ann, &cases).await;

    // The suggested command teleports when the player sends it.
    let said = run(&mut ann, "tp @s 4 ~ 6").await;
    assert!(
        format!("{said:?}").contains("Teleported Ann to 4.500000, "),
        "{said:?}"
    );

    let (mut bob, _) = crate::common::worlds::join(&instance, "Bob").await;
    seen(&mut bob, 800).await;
    let refused = run(&mut bob, "locate poi home").await;
    assert_eq!(refused, [message("Unknown or incomplete command: locate")]);
    assert_eq!(
        answer(&mut ann, "locate poi banana").await,
        "Can't find element 'minecraft:banana' of type 'minecraft:point_of_interest_type'"
    );
    instance.shutdown().await;
}
