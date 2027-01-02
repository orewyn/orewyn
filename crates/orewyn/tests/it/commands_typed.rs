//! Commands that a plugin declares in code: typed arguments, the answer and the
//! completions that the plugin itself has.

use crate::common::scene::{self, In, Stage as _};
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{Seen, StubSessionService, TestClient};

use crate::common;

use super::commands::replies::{reply, reply_until};
use super::commands::{ann_and_bob, commands_in, with_commands};
use common::answers::{answered, seen_until};
use common::clients::only;
use common::lists::{Lists, may};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message};

mod capitals;
mod nested;
mod online;

#[tokio::test]
async fn a_command_method_gets_typed_arguments_and_its_return_is_the_answer() {
    let dir = scene::add(only("test:commands"));
    let (_lists, _dir, instance) = commands_in("typed", dir).await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    // The literal wins over `<name:word>`, whatever order the code has them in.
    assert_eq!(reply(&mut bob, "kit list").await, [message("list of kits")]);
    assert_eq!(reply(&mut bob, "kit iron").await, [message("show iron")]);
    // A syntax above the sender's level does not exist for the sender.
    assert!(may(&ann, "kit give <who>") && !may(&bob, "kit give"));
    let both = |got: &[Seen]| {
        let gave = format!("{got:?}");
        gave.contains("give 2 3 true") && gave.contains("nothing to give")
    };
    reply_until(&mut ann, "kit give @a 3 true", both).await;
    assert_eq!(
        reply(&mut ann, "kit give Zed 3 true").await,
        [message("No player was found")]
    );
    In(&instance, "orewyn:lobby").arrange("teleport", "Bob 10 70 10");
    let moved = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Teleport { .. }));
    seen_until(&mut bob, moved).await;
    let at = format!("{:?}", reply(&mut bob, "kit at ~ ~1 5 over  there").await);
    assert!(at.contains("at 10.5 71 5.5: over  there"), "{at}");
    // A whole x or z is the middle of the block; written with a point, it stays.
    let at = format!("{:?}", reply(&mut bob, "kit at 10 71 5.0 x").await);
    assert!(at.contains("at 10.5 71 5: x"), "{at}");
    instance.shutdown().await;
}

/// A client asks before a click runs a command that needs a restricted node, so
/// every node that a player without an operator level may not use is one.
#[tokio::test]
async fn an_operator_gets_a_tree_that_restricts_what_others_may_not_run() {
    let (_lists, _dir, instance) = with_commands("restricted").await;
    let (ann, bob) = ann_and_bob(&instance).await;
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
    let offered = |s: &Seen| matches!(s, Seen::Suggestions(..));
    let found = seen_until(client, |got| got.iter().any(offered)).await;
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
    let (_lists, _dir, instance) = with_commands("suggest").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    answered(&mut ann, "no-such-command").await;
    assert_eq!(
        reply(&mut ann, "base add north").await,
        [message("added north")]
    );
    reply(&mut ann, "base add south").await;
    assert_eq!(completions(&mut ann, "/base go ").await, ["north", "south"]);
    assert_eq!(completions(&mut ann, "/base go s").await, ["south"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn each_kind_of_argument_is_read_as_vanilla_reads_it() {
    let (_lists, _dir, instance) = with_commands("values").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    answered(&mut ann, "no-such-command").await;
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
        assert_eq!(reply(&mut ann, line).await, [message(answer)], "{line}");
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
        assert_eq!(reply(&mut ann, line).await, [message(answer)], "{line}");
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
    answered(&mut ann, "no-such-command").await;
    assert_eq!(
        reply(&mut ann, "who Ann zed").await,
        [message("who [\"minecraft:player\"] Zed false")]
    );
    assert_eq!(
        reply(&mut ann, "who Ann Nobody").await,
        [message("That player does not exist")]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn an_offline_player_argument_takes_a_selector() {
    let (_lists, _dir, instance) = with_commands("profiles").await;
    let (mut ann, _bob) = ann_and_bob(&instance).await;
    for (line, answer) in [
        ("named @a", "named Ann, Bob"),
        ("named @a[name=Bob]", "named Bob"),
        ("named bob", "named Bob"),
        ("named @a[name=Cat]", "No player was found"),
        ("who @s @a[name=Bob]", "who [\"minecraft:player\"] Bob true"),
        ("who @s @a", "[red]Only one player is allowed"),
    ] {
        assert_eq!(reply(&mut ann, line).await, [message(answer)], "{line}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_names_the_players_that_it_takes() {
    let (_lists, _dir, instance) = with_commands("names").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    assert_eq!(
        reply(&mut ann, "greet Bob @a").await,
        [message("greeted Bob of Ann, Bob")]
    );
    assert_eq!(
        reply(&mut bob, "greet Ann Bob").await,
        [message("greeted Ann of Bob")]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_lists_who_is_online_and_reads_the_world() {
    let (_lists, _dir, instance) = with_commands("census").await;
    let (mut ann, _bob) = ann_and_bob(&instance).await;
    let census = |got: &[Seen]| {
        let said = format!("{got:?}");
        said.contains("Ann, Bob seed ") && said.contains("aged true")
    };
    reply_until(&mut ann, "census", census).await;
    let roll = |got: &[Seen]| format!("{got:?}").contains("Ann, Bob seed ");
    reply_until(&mut ann, "roll", roll).await;
    instance.shutdown().await;
}
