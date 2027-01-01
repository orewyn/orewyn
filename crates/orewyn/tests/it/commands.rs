//! Commands, operator levels and the access lists (milestone 0.2.4).

use crate::common;

use common::answers::until_client;
use common::answers::{answered, seen_until};
use common::clients::only;
use common::lists::{Lists, may, offline, refused, stops};
use common::movement::PATIENCE;
use common::plugins::{self, Dir};
use common::worlds::{TWO_WORLDS, join, message, nothing_for};
use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Seen, TestClient};
use replies::{list_when, reply};

mod experience;
pub(super) mod replies;

/// `Ann` and `Bob`, joined and past what the join sends.
pub(super) async fn ann_and_bob(instance: &Instance) -> (TestClient, TestClient) {
    let (mut ann, _) = join(instance, "Ann").await;
    let (mut bob, _) = join(instance, "Bob").await;
    // One word for both, so that neither has a mark left to read.
    instance.command("say past-the-join");
    let past = |got: &[Seen]| format!("{got:?}").contains("past-the-join");
    seen_until(&mut ann, past).await;
    seen_until(&mut bob, past).await;
    (ann, bob)
}

/// An instance with two worlds and the plugin of the commands. The lists and
/// the plugin folder are to be held: the instance reloads when its plugin
/// directory goes away.
pub(super) async fn with_commands(name: &str) -> (Lists, Dir, Instance) {
    commands_in(name, only("test:commands")).await
}

/// [`with_commands`] on the packages of `dir`.
pub(super) async fn commands_in(name: &str, dir: Dir) -> (Lists, Dir, Instance) {
    let lists = Lists::new(name);
    // Bob is no operator and sends more commands than one who types them would.
    let spam = "command-spam-threshold-seconds = 1000\n";
    let toml = format!("{}{spam}{TWO_WORLDS}", lists.toml());
    let instance = plugins::start(&dir, &toml).await;
    (lists, dir, instance)
}

#[tokio::test]
async fn the_tree_and_the_commands_follow_the_operator_level() {
    let lists = Lists::new("tree");
    let instance = common::start(&offline(&lists, TWO_WORLDS)).await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    assert!(may(&ann, "stop") && may(&bob, "help") && may(&bob, "msg <"));
    assert!(!may(&bob, "stop") && !may(&bob, "op "));
    let answer = answered(&mut bob, "stop").await;
    assert_eq!(answer, [message("Unknown or incomplete command: stop")]);
    assert!(!stops(&instance).await);
    answered(&mut ann, "op Bob").await;
    until_client(&mut bob, |c| may(c, "stop")).await;
    let id = offline_uuid("Bob").to_string();
    let ops = list_when(&lists, "ops.json", |ops| ops.contains(&id)).await;
    assert!(ops.contains("\"bypassesPlayerLimit\""), "{ops}");
    bob.complete("/gam").await.unwrap();
    let words = vec!["gamemode".to_owned(), "gamerule".to_owned()];
    let wanted = Seen::Suggestions(1, 3, words);
    seen_until(&mut bob, |got| got.contains(&wanted)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn talk_teleport_and_game_mode_reach_the_clients() {
    let lists = Lists::new("talk");
    let instance = common::start(&offline(&lists, TWO_WORLDS)).await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    bob.command("msg Ann psst").await.unwrap();
    seen_until(&mut ann, |got| format!("{got:?}").contains("psst")).await;
    bob.command("me waves").await.unwrap();
    seen_until(&mut ann, |got| format!("{got:?}").contains("* Bob waves")).await;
    ann.command("gamemode creative Bob").await.unwrap();
    seen_until(&mut bob, |got| got.contains(&Seen::GameMode(1))).await;
    ann.command("tp Bob 3 70 4").await.unwrap();
    let there =
        |s: &Seen| matches!(s, Seen::Teleport { position, .. } if *position == (3.5, 70.0, 4.5));
    seen_until(&mut bob, |got| got.iter().any(there)).await;
    instance.command("say from the console");
    let said = |got: &[Seen]| format!("{got:?}").contains("from the console");
    seen_until(&mut bob, said).await;
    instance.command("stop");
    let stats = instance.kernel_stats();
    tokio::time::timeout(PATIENCE, stats.stop_requested())
        .await
        .expect("stop is requested");
    instance.shutdown().await;
}

#[tokio::test]
async fn vanilla_ban_and_whitelist_files_decide_who_joins() {
    let lists = Lists::new("bans");
    let (eve, cat) = (offline_uuid("Eve"), offline_uuid("Cat"));
    lists.write(
        "banned-players.json",
        &format!(
            r#"[{{"uuid":"{eve}","name":"Eve","created":"2025-01-01 10:00:00 +0000","source":"Server","expires":"forever","reason":"grief"}}]"#
        ),
    );
    lists.write(
        "whitelist.json",
        &format!(r#"[{{"uuid":"{cat}","name":"Cat"}}]"#),
    );
    let instance = common::start(&offline(&lists, "white-list = true\n")).await;
    assert!(refused(&instance, "Eve").await.unwrap().contains("grief"));
    assert!(refused(&instance, "Bob").await.is_some());
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut cat, _) = join(&instance, "Cat").await;
    ann.command("ban Cat spam").await.unwrap();
    let mut kicked = String::new();
    while let Ok(Some(s)) = cat.next_seen(PATIENCE).await {
        if let Seen::Disconnected(reason) = s {
            kicked = reason;
            break;
        }
    }
    assert!(kicked.contains("spam"), "{kicked}");
    let banned = |list: &str| list.contains("Cat") && list.contains("spam");
    list_when(&lists, "banned-players.json", banned).await;
    answered(&mut ann, "pardon Cat").await;
    list_when(&lists, "banned-players.json", |list| !list.contains("Cat")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_adds_commands_behind_a_named_permission() {
    let (_lists, _dir, instance) = with_commands("plugin").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    assert!(may(&ann, "warp <place>") && !may(&bob, "warp"));
    ann.complete("/warp ").await.unwrap();
    let places = vec!["blue".to_owned(), "red".to_owned()];
    let wanted = Seen::Suggestions(6, 0, places);
    seen_until(&mut ann, |got| got.contains(&wanted)).await;
    assert_eq!(reply(&mut ann, "warp red").await, [message("warp red")]);
    assert_eq!(reply(&mut bob, "hello").await, [message("hello false")]);
    answered(&mut ann, "op Bob").await;
    until_client(&mut bob, |c| may(c, "warp")).await;
    // Past what Bob was told of the op.
    answered(&mut bob, "no-such-command").await;
    assert_eq!(reply(&mut bob, "hello").await, [message("hello true")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_operator_is_told_its_level_so_the_game_mode_switcher_works() {
    let lists = Lists::new("switcher");
    let instance = common::start(&offline(&lists, TWO_WORLDS)).await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    assert_eq!(ann.operator_level(), Some(4));
    assert_eq!(bob.operator_level(), Some(0));
    ann.ask_game_mode(1).await.unwrap();
    seen_until(&mut ann, |got| got.contains(&Seen::GameMode(1))).await;
    bob.ask_game_mode(1).await.unwrap();
    nothing_for(&mut bob, 800, |s| *s == Seen::GameMode(1)).await;
    answered(&mut ann, "op Bob").await;
    until_client(&mut bob, |c| c.operator_level() == Some(4)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_admin_changes_the_level_of_a_named_permission() {
    let lists = Lists::new("level");
    let toml = format!(
        "{}{TWO_WORLDS}[commands.permissions]\n\"test:warp\" = 0\n",
        lists.toml()
    );
    let dir = only("test:commands");
    let instance = plugins::start(&dir, &toml).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    until_client(&mut bob, |c| may(c, "warp")).await;
    instance.shutdown().await;
}
