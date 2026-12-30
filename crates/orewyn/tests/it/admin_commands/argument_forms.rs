//! The argument forms of the commands that operate the instance.

use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;

use crate::commands::ann_and_bob;
use common::answers::answered;
use common::lists::{Lists, offline, run};
use common::movement::PATIENCE;
use common::rcon::{self, Rcon};
use common::worlds::message;

/// Ann, who is an operator, Bob, and the console over RCON.
async fn started(name: &str) -> (Instance, TestClient, TestClient, Rcon, Lists) {
    let lists = Lists::new(name);
    let toml = offline(&lists, rcon::CONFIG);
    let instance = common::start(&toml).await;
    let (ann, bob) = ann_and_bob(&instance).await;
    let console = rcon::logged_in(&instance).await;
    (instance, ann, bob, console, lists)
}

/// The reason of the disconnect that a client gets.
async fn kicked(client: &mut TestClient) -> String {
    while let Ok(Some(s)) = client.next_seen(PATIENCE).await {
        if let Seen::Disconnected(reason) = s {
            return reason;
        }
    }
    panic!("not disconnected")
}

#[tokio::test]
async fn help_answers_for_a_path_and_list_gives_uuids() {
    let (instance, _ann, mut bob, mut console, _lists) = started("forms-help").await;
    let said = console.run("help whitelist add").await;
    assert_eq!(said, "/whitelist add <name>");
    assert_eq!(console.run("help whitelist nope").await, "Unknown command");
    // What the sender may not run is not shown.
    let said = run(&mut bob, "help whitelist add").await;
    assert_eq!(said, [message("Unknown command")]);
    let (ann, bob) = (offline_uuid("Ann"), offline_uuid("Bob"));
    assert_eq!(
        console.run("list uuids").await,
        format!("There are 2 of a max of 20 players online: Ann ({ann}), Bob ({bob})")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn the_access_lists_take_a_selector() {
    let (instance, mut ann, _bob, mut console, lists) = started("forms-lists").await;
    let said = answered(&mut ann, "whitelist add @a").await;
    assert!(
        said.contains(&message("Added Bob to the whitelist")),
        "{said:?}"
    );
    assert!(lists.read("whitelist.json").contains("Bob"));
    assert_eq!(
        console.run("whitelist add @a").await,
        "Player is already whitelisted"
    );
    answered(&mut ann, "whitelist remove @a").await;
    assert!(!lists.read("whitelist.json").contains("Bob"));

    let said = answered(&mut ann, "op @a[name=Bob, limit=1]").await;
    assert!(
        said.contains(&message("Made Bob a server operator")),
        "{said:?}"
    );
    assert!(lists.read("ops.json").contains("Bob"));
    let said = answered(&mut ann, "deop @a[name=Bob]").await;
    assert!(
        said.contains(&message("Made Bob no longer a server operator")),
        "{said:?}"
    );
    assert!(!lists.read("ops.json").contains("Bob"));

    let said = answered(&mut ann, "pardon @s").await;
    assert_eq!(said, [message("Nothing changed. The player isn't banned")]);
    assert_eq!(
        console.run("op @e").await,
        "Only players may be affected by this command, but the provided selector includes entities"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_selector_in_a_reason_becomes_the_names() {
    let (instance, mut ann, mut bob, mut console, lists) = started("forms-reason").await;
    ann.command("kick Bob seen by @s").await.unwrap();
    assert!(kicked(&mut bob).await.contains("seen by Ann"));
    console.run("ban Cat ask @a").await;
    assert!(lists.read("banned-players.json").contains("ask Ann"));
    console.run("ban-ip 203.0.113.9 ask @a").await;
    assert!(lists.read("banned-ips.json").contains("ask Ann"));
    instance.shutdown().await;
}
