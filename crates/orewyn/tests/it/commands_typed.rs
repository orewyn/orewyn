//! Commands that a plugin declares in code: typed arguments, the answer and the
//! completions that the plugin itself has.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{Seen, StubSessionService, TestClient};

use crate::common;

use common::clients::only;
use common::lists::{Lists, may, run};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};

mod capitals;
mod nested;

#[tokio::test]
async fn a_command_method_gets_typed_arguments_and_its_return_is_the_answer() {
    let lists = Lists::new("typed");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    // The literal wins over `<name:word>`, whatever order the code has them in.
    assert_eq!(run(&mut bob, "kit list").await, [message("list of kits")]);
    assert_eq!(run(&mut bob, "kit iron").await, [message("show iron")]);
    // A syntax above the sender's level does not exist for the sender.
    assert!(may(&ann, "kit give <who>") && !may(&bob, "kit give"));
    let gave = format!("{:?}", run(&mut ann, "kit give @a 3 true").await);
    assert!(gave.contains("give 2 3 true"), "{gave}");
    assert!(gave.contains("nothing to give"), "{gave}");
    assert_eq!(
        run(&mut ann, "kit give Zed 3 true").await,
        [message("No player was found")]
    );
    ann.command("tp Bob 10 70 10").await.unwrap();
    seen(&mut bob, 800).await;
    let at = format!("{:?}", run(&mut bob, "kit at ~ ~1 5 over  there").await);
    assert!(at.contains("at 10.5 71 5.5: over  there"), "{at}");
    // A whole x or z is the middle of the block; written with a point, it stays.
    let at = format!("{:?}", run(&mut bob, "kit at 10 71 5.0 x").await);
    assert!(at.contains("at 10.5 71 5: x"), "{at}");
    instance.shutdown().await;
}

/// A client asks before a click runs a command that needs a restricted node, so
/// every node that a player without an operator level may not use is one.
#[tokio::test]
async fn an_operator_gets_a_tree_that_restricts_what_others_may_not_run() {
    let lists = Lists::new("restricted");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    let restricted = ann.restricted_commands();
    let is = |line: &str| restricted.iter().any(|r| r == line);
    // Built-in commands with a level, their aliases, and `execute` down to its steps.
    for line in [
        "gamemode",
        "gamemode <mode>",
        "tp",
        "execute",
        "execute run",
    ] {
        assert!(is(line), "{line}: {restricted:?}");
    }
    // The syntax of a plugin command that needs a level, not the command itself.
    assert!(is("kit give"), "{restricted:?}");
    for line in ["help", "msg", "tell", "kit", "kit list", "kit <name>"] {
        assert!(!is(line), "{line}: {restricted:?}");
    }
    // Who is no operator gets only what they may run, so nothing to ask about.
    assert_eq!(bob.restricted_commands(), [""; 0]);
    instance.shutdown().await;
}

/// What the client is offered for `line`.
pub(super) async fn completions(client: &mut TestClient, line: &str) -> Vec<String> {
    client.complete(line).await.unwrap();
    let found = seen(client, 800).await;
    found
        .into_iter()
        .find_map(|s| match s {
            Seen::Suggestions(_, _, words) => Some(words),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no completions for {line}"))
}

#[tokio::test]
async fn a_plugin_completes_words_that_it_added_a_moment_ago() {
    let lists = Lists::new("suggest");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 400).await;
    assert_eq!(
        run(&mut ann, "base add north").await,
        [message("added north")]
    );
    run(&mut ann, "base add south").await;
    assert_eq!(completions(&mut ann, "/base go ").await, ["north", "south"]);
    assert_eq!(completions(&mut ann, "/base go s").await, ["south"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn each_kind_of_argument_is_read_as_vanilla_reads_it() {
    let lists = Lists::new("values");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 400).await;
    for (line, answer) in [
        ("measure 2.5 4.5s", "measured 2.5 for 4500ms"),
        ("measure 0 2d", "measured 0 for 2400000ms"),
        (
            "name stone oak_stairs[facing=east] orewyn:lobby",
            "named minecraft:stone oak_stairs[facing=east] orewyn:lobby",
        ),
        ("who @a Ann", "who [\"minecraft:player\"] Ann true"),
        ("who Ann Zed", "who [\"minecraft:player\"] Zed false"),
        ("maybe", "maybe None None"),
        ("maybe 3", "maybe Some(3) None"),
        ("maybe 3 x", "maybe Some(3) Some(\"x\")"),
    ] {
        assert_eq!(run(&mut ann, line).await, [message(answer)], "{line}");
    }
    // Vanilla's words, and the line up to the word that is wrong.
    for (line, answer) in [
        (
            "measure 11 1s",
            "Double must not be more than 10, found 11: measure <--[HERE]",
        ),
        ("measure 1 1h", "Invalid unit: measure 1 <--[HERE]"),
        ("name dirtt stone orewyn:lobby", "Unknown item 'dirtt'"),
        (
            "name stone stonee orewyn:lobby",
            "Unknown block type 'minecraft:stonee'",
        ),
        ("name stone stone nowhere", "Unknown dimension 'nowhere'"),
        ("who @e[type=cow] Ann", "No entity was found"),
    ] {
        assert_eq!(run(&mut ann, line).await, [message(answer)], "{line}");
    }
    assert!(
        completions(&mut ann, "/name stone stone ")
            .await
            .contains(&"orewyn:lobby".to_owned())
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_command_waits_for_the_profile_of_a_player_who_was_never_here() {
    let stub = StubSessionService::start().await.unwrap();
    stub.register("Zed", Uuid::from_u128(7));
    let lists = Lists::new("profile");
    let toml = format!(
        "services-discovery-url = {:?}\nuser-cache-file = {:?}\n{}{TWO_WORLDS}",
        stub.discovery_url(),
        lists.path("usercache.json"),
        lists.toml(),
    );
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let mut ann = TestClient::connect(instance.local_addr()).await.unwrap();
    ann.login("Ann", |name, server| {
        stub.join(name, server, Uuid::from_u128(1));
    })
    .await
    .unwrap();
    ann.configure(None).await.unwrap();
    ann.join().await.unwrap();
    seen(&mut ann, 400).await;
    assert_eq!(
        run(&mut ann, "who Ann zed").await,
        [message("who [\"minecraft:player\"] Zed false")]
    );
    assert_eq!(
        run(&mut ann, "who Ann Nobody").await,
        [message("That player does not exist")]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_names_the_players_that_it_takes() {
    let lists = Lists::new("names");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    assert_eq!(
        run(&mut ann, "greet Bob @a").await,
        [message("greeted Bob of Ann, Bob")]
    );
    assert_eq!(
        run(&mut bob, "greet Ann Bob").await,
        [message("greeted Ann of Bob")]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_lists_who_is_online_and_reads_the_world() {
    let lists = Lists::new("census");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    let said = format!("{:?}", run(&mut ann, "census").await);
    assert!(said.contains("Ann, Bob seed "), "{said}");
    assert!(said.contains("aged true"), "{said}");
    let said = format!("{:?}", run(&mut ann, "roll").await);
    assert!(said.contains("Ann, Bob seed "), "{said}");
    instance.shutdown().await;
}
