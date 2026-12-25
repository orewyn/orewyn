//! Commands, operator levels and the access lists (milestone 0.2.4).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::{SCOPES, only};
use common::lists::{Lists, may, offline, refused, run, stops};
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::auth::offline_uuid;
#[tokio::test]
async fn the_tree_and_the_commands_follow_the_operator_level() {
    let lists = Lists::new("tree");
    let instance = common::start(&offline(&lists, TWO_WORLDS)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    assert!(may(&ann, "stop") && may(&bob, "help") && may(&bob, "msg <"));
    assert!(!may(&bob, "stop") && !may(&bob, "op "));
    let answer = run(&mut bob, "stop").await;
    assert_eq!(answer, [message("Unknown or incomplete command: stop")]);
    assert!(!stops(&instance).await);
    run(&mut ann, "op Bob").await;
    seen(&mut bob, 400).await;
    assert!(may(&bob, "stop"));
    let ops = lists.read("ops.json");
    assert!(ops.contains(&offline_uuid("Bob").to_string()), "{ops}");
    assert!(ops.contains("\"bypassesPlayerLimit\""), "{ops}");
    bob.complete("/gam").await.unwrap();
    let found = seen(&mut bob, 800).await;
    assert!(
        found.contains(&Seen::Suggestions(
            1,
            3,
            vec!["gamemode".to_owned(), "gamerule".to_owned()]
        )),
        "{found:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn talk_teleport_and_game_mode_reach_the_clients() {
    let lists = Lists::new("talk");
    let instance = common::start(&offline(&lists, TWO_WORLDS)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    run(&mut bob, "msg Ann psst").await;
    let got = seen(&mut ann, 400).await;
    assert!(format!("{got:?}").contains("psst"), "{got:?}");
    run(&mut bob, "me waves").await;
    let got = seen(&mut ann, 400).await;
    assert!(format!("{got:?}").contains("* Bob waves"), "{got:?}");
    ann.command("gamemode creative Bob").await.unwrap();
    let got = seen(&mut bob, 800).await;
    assert!(got.contains(&Seen::GameMode(1)), "{got:?}");
    ann.command("tp Bob 3 70 4").await.unwrap();
    let got = seen(&mut bob, 800).await;
    assert!(
        got.iter()
            .any(|s| matches!(s, Seen::Teleport { position, .. } if *position == (3.5, 70.0, 4.5))),
        "{got:?}"
    );
    instance.command("say from the console");
    let got = seen(&mut bob, 800).await;
    assert!(format!("{got:?}").contains("from the console"), "{got:?}");
    instance.command("stop");
    seen(&mut bob, 400).await;
    assert!(stops(&instance).await);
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
    let banned = lists.read("banned-players.json");
    assert!(
        banned.contains("Cat") && banned.contains("spam"),
        "{banned}"
    );
    run(&mut ann, "pardon Cat").await;
    assert!(!lists.read("banned-players.json").contains("Cat"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_adds_commands_behind_a_named_permission() {
    for scope in SCOPES {
        let lists = Lists::new("plugin");
        let toml = format!("{}{TWO_WORLDS}", lists.toml());
        // Held: the instance reloads when its plugin directory goes away.
        let dir = only("test:commands", scope);
        let instance = plugins::start(&dir, &toml).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        seen(&mut ann, 400).await;
        seen(&mut bob, 400).await;
        assert!(may(&ann, "warp <place>") && !may(&bob, "warp"), "{scope}");
        ann.complete("/warp ").await.unwrap();
        let found = seen(&mut ann, 800).await;
        let places = vec!["blue".to_owned(), "red".to_owned()];
        assert!(
            found.contains(&Seen::Suggestions(6, 0, places)),
            "{scope}: {found:?}"
        );
        assert_eq!(
            run(&mut ann, "warp red").await,
            [message("warp red")],
            "{scope}"
        );
        assert_eq!(
            run(&mut bob, "hello").await,
            [message("hello false")],
            "{scope}"
        );
        run(&mut ann, "op Bob").await;
        seen(&mut bob, 400).await;
        assert!(may(&bob, "warp"), "{scope}");
        assert_eq!(
            run(&mut bob, "hello").await,
            [message("hello true")],
            "{scope}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn an_operator_is_told_its_level_so_the_game_mode_switcher_works() {
    let lists = Lists::new("switcher");
    let instance = common::start(&offline(&lists, TWO_WORLDS)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    assert_eq!(ann.operator_level(), Some(4));
    assert_eq!(bob.operator_level(), Some(0));
    ann.ask_game_mode(1).await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(got.contains(&Seen::GameMode(1)), "{got:?}");
    bob.ask_game_mode(1).await.unwrap();
    let got = seen(&mut bob, 800).await;
    assert!(!got.contains(&Seen::GameMode(1)), "{got:?}");
    run(&mut ann, "op Bob").await;
    seen(&mut bob, 400).await;
    assert_eq!(bob.operator_level(), Some(4));
    instance.shutdown().await;
}

#[tokio::test]
async fn an_admin_changes_the_level_of_a_named_permission() {
    let lists = Lists::new("level");
    let toml = format!(
        "{}{TWO_WORLDS}[commands.permissions]\n\"test:warp\" = 0\n",
        lists.toml()
    );
    let dir = only("test:commands", "");
    let instance = plugins::start(&dir, &toml).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut bob, 400).await;
    assert!(may(&bob, "warp"));
    instance.shutdown().await;
}
