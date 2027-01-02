//! Selectors and `execute` chains give the targets and answers that vanilla gives to the same
//! lines. `cargo xtask selector-record` records vanilla's answers.

use std::path::Path;

use serde_json::Value;

use crate::common::answers::{answered, seen_until, up_to_now};
use crate::common::building::{joined, world};
use crate::common::lists::Lists;
use crate::common::rcon::Rcon;
use crate::common::scene::start;
use crate::common::worlds::message;
use orewyn::tools::testclient::Seen;

const PASSWORD: &str = "eight888";

fn read(file: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/selectors")
        .join(file);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn lines<'a>(value: &'a Value, key: &str) -> Vec<&'a str> {
    let list = value[key].as_array().unwrap();
    list.iter().map(|v| v.as_str().unwrap()).collect()
}

#[tokio::test]
async fn selectors_and_execute_answer_as_vanilla_does() {
    let lists = Lists::new("selectors");
    let rcon = format!("[rcon]\nenabled = true\nport = 0\npassword = \"{PASSWORD}\"\n");
    let config = format!("{}{rcon}{}", lists.toml(), world("creative", 0.5, None));
    let cases = read("cases.json");
    let recorded = read("recording.json");
    let instance = start(&config, "stone").await;
    let mut players = Vec::new();
    for name in lines(&cases, "players") {
        players.push(joined(&instance, name).await);
    }
    let mut rcon = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(rcon.login(PASSWORD).await.unwrap());
    for line in lines(&cases, "setup") {
        rcon.run(line).await;
        // A player reads what the command did to it, and confirms a teleport.
        for player in &mut players {
            up_to_now(&instance, player).await;
        }
    }
    let answers = lines(&recorded, "answers");
    let lines = lines(&cases, "cases");
    assert_eq!(lines.len(), answers.len());
    let mut wrong = Vec::new();
    for (line, want) in lines.into_iter().zip(answers) {
        // Vanilla's RCON puts nothing between the lines of an answer.
        let got = rcon.run(line).await.replace('\n', "");
        if got != want {
            wrong.push(format!("{line}\n  vanilla: {want}\n  Orewyn:  {got}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    instance.shutdown().await;
}

/// What the sender and the others see of a chain, and what a client is told of it.
#[tokio::test]
async fn execute_speaks_as_its_entity_and_the_client_can_complete_it() {
    let lists = Lists::new("execute-client");
    let config = format!("{}{}", lists.toml(), world("creative", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;

    answered(&mut ann, "execute as Bob run say hello").await;
    let hello = message("[Bob] hello");
    seen_until(&mut bob, |heard| heard.contains(&hello)).await;

    // A chain that forked says nothing about the entities it failed for.
    let said = answered(&mut ann, "execute as @a run msg Nobody hi").await;
    assert_eq!(said, []);
    let said = answered(&mut ann, "gamemode creative @e").await;
    let refused = "Only players may be affected by this command, but the provided selector \
                   includes entities";
    assert_eq!(said, [message(refused)]);
    // Below level 2 no selector is allowed.
    let said = answered(&mut bob, "msg @a hi").await;
    assert_eq!(said, [message("Selector not allowed")]);

    ann.complete("/execute as @a run gamem").await.unwrap();
    let gamemode = Seen::Suggestions(19, 5, vec!["gamemode".to_owned()]);
    seen_until(&mut ann, |found| found.contains(&gamemode)).await;
    instance.shutdown().await;
}

/// A line cannot nest or fan out without end, nor send anything outside the world.
#[tokio::test]
async fn a_line_is_bounded_in_what_it_costs_and_where_it_goes() {
    let lists = Lists::new("execute-bounds");
    let config = format!("{}{}", lists.toml(), world("creative", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let _bob = joined(&instance, "Bob").await;

    let nested = format!("{}execute if entity @s", "execute run ".repeat(2500));
    let said = answered(&mut ann, &nested).await;
    assert_eq!(said, [message("Test passed. Count: 1")]);
    let forks = format!("execute {}run say x", "as @a ".repeat(20));
    let said = answered(&mut ann, &forks).await;
    assert_eq!(said, [message("Too many command forks (maximum 65536)")]);
    let far = "execute positioned 1e308 0 0 positioned ~1e308 ~ ~ run tp @s ~ ~ ~";
    let said = answered(&mut ann, far).await;
    assert_eq!(said, [message("Invalid position for teleport")]);
    instance.shutdown().await;
}
