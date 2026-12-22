//! Commands, operator levels and the access lists (milestone 0.2.4).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};
use loam_testclient::auth::offline_uuid;
use loam_testclient::{LoginOutcome, Seen, TestClient};

/// A directory with the four vanilla lists, where Ann is an operator.
struct Lists {
    dir: PathBuf,
}

impl Lists {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("loam-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lists = Self { dir };
        let ann = offline_uuid("Ann");
        lists.write(
            "ops.json",
            &format!(r#"[{{"uuid":"{ann}","name":"Ann","level":4}}]"#),
        );
        lists
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.dir.join(file), text).unwrap();
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.join(file)).unwrap_or_default()
    }

    /// The config lines that point at the files.
    fn toml(&self) -> String {
        let path = |f: &str| self.dir.join(f).display().to_string();
        format!(
            "ops-file = {:?}\nwhitelist-file = {:?}\n\
             banned-players-file = {:?}\nbanned-ips-file = {:?}\n",
            path("ops.json"),
            path("whitelist.json"),
            path("banned-players.json"),
            path("banned-ips.json"),
        )
    }
}

impl Drop for Lists {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn offline(lists: &Lists, rest: &str) -> String {
    format!("online-mode = false\n{}{rest}", lists.toml())
}

/// Whether `stop` has run.
async fn stops(instance: &loam_server::Instance) -> bool {
    let stats = instance.kernel_stats();
    tokio::time::timeout(Duration::from_millis(500), stats.stop_requested())
        .await
        .is_ok()
}

/// Runs a command and returns what the client sees of it.
async fn run(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    seen(client, 800).await
}

fn may(client: &TestClient, start: &str) -> bool {
    client.command_tree().iter().any(|l| l.starts_with(start))
}

/// The text of the disconnect that answers a login, if it is refused.
async fn refused(instance: &loam_server::Instance, name: &str) -> Option<String> {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    match client.login(name, |_, _| {}).await.unwrap() {
        LoginOutcome::Disconnected(reason) => Some(reason.to_string()),
        LoginOutcome::Finished(_) => None,
    }
}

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
        found.contains(&Seen::Suggestions(1, 3, vec!["gamemode".to_owned()])),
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
            .any(|s| matches!(s, Seen::Teleport { position, .. } if *position == (3.0, 70.0, 4.0))),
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
    while let Ok(Some(s)) = cat.next_seen(Duration::from_secs(2)).await {
        if let Seen::Disconnected(reason) = s {
            kicked = reason;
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
async fn a_command_method_gets_typed_arguments_and_its_return_is_the_answer() {
    let lists = Lists::new("typed");
    let toml = format!("{}{TWO_WORLDS}", lists.toml());
    let dir = only("test:commands", "");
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
    assert!(at.contains("at 10 71 5: over  there"), "{at}");
    instance.shutdown().await;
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
