//! The chat that the game instances of a cluster share through the service
//! instance
//! ([ADR-0473](../../../../docs/adr/ADR-0473-chat-goes-through-the-service-instance.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::instance::{Instance, Proxy, Service, WorldProviders};
use orewyn::net::link::{InstanceName, Role, certs};
use orewyn::tools::testclient::{Seen, TestClient};

use super::messages::{WAIT, start_proxy};
use super::play::join;
use super::service::{cluster, service_config};
use crate::common;
use common::clients::only;
use common::lists::Lists;
use common::plugins::{Dir, config_text};
use common::worlds::seen;

/// Game instance `n` with the plugins of `plugins`, linked to the service at
/// `service`, and a proxy of its own.
async fn server(dir: &Path, n: u8, plugins: &Dir, service: &str) -> (Instance, Proxy) {
    let (name, front) = (format!("game-{n}"), format!("proxy-{n}"));
    for (instance, role) in [(&name, Role::Game), (&front, Role::Proxy)] {
        // `cluster` has issued `game-1`.
        if !dir.join(format!("{instance}.key")).exists() {
            let instance: InstanceName = instance.parse().unwrap();
            certs::issue(dir, &instance, role, 1).unwrap();
        }
    }
    let lists = Lists::new(&format!("chat-{n}"));
    let (certificates, cache) = (dir.display(), common::user_cache());
    let outbox = dir.join(format!("{name}.db"));
    let extra = format!(
        "user-cache-file = {cache:?}\n{}mode = \"game\"\n\
         [cluster]\nname = \"{name}\"\ncertificates = '{certificates}'\n\
         listen = \"127.0.0.1:0\"\noutbox = '{}'\n[cluster.service]\nservice-1 = \"{service}\"\n\
         [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         spawn = [0.5, 63.0, 0.5]\n",
        lists.toml(),
        outbox.display()
    );
    let config = Config::from_toml(&config_text(plugins, &extra)).unwrap();
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    let game = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let mut games = String::new();
    writeln!(games, "{name} = \"{}\"", game.local_addr()).unwrap();
    let proxy = start_proxy(dir, &front, &games, "").await;
    let mut linked = proxy.linked();
    tokio::time::timeout(WAIT, linked.wait_for(|linked| linked.len() == 1))
        .await
        .unwrap()
        .unwrap();
    linked_to_service(&game, true).await;
    (game, proxy)
}

/// Joins, and waits until the game instance has the player: the proxy lets a
/// client into play before that, and a line said then would miss it.
async fn arrive(proxy: &Proxy, name: &str, shown: &str) -> TestClient {
    let mut client = join(proxy.local_addr(), name).await;
    client.say("here").await.unwrap();
    hears(&mut client, &format!("{shown} here")).await;
    client
}

async fn linked_to_service(game: &Instance, wanted: bool) {
    let mut linked = game.service_linked();
    tokio::time::timeout(WAIT, linked.wait_for(|up| *up == wanted))
        .await
        .unwrap()
        .unwrap();
}

/// The chat lines of `<name> message` form that the client reads up to `line`,
/// which must arrive.
async fn hears(client: &mut TestClient, line: &str) -> Vec<String> {
    let started = Instant::now();
    let mut lines = Vec::new();
    while lines.last().is_none_or(|last| last != line) {
        assert!(started.elapsed() < WAIT, "no {line:?} after {lines:?}");
        match client.next_seen(Duration::from_secs(1)).await.unwrap() {
            Some(Seen::Message(said)) if said.starts_with('<') || said.starts_with('[') => {
                lines.push(said);
            }
            Some(Seen::Disconnected(why)) => panic!("disconnected before {line:?}: {why}"),
            _ => {}
        }
    }
    lines
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_reaches_the_players_of_every_game_instance() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let address = service.local_addr().to_string();
    // The plugin of the first instance formats every line, which crosses.
    let (formats, none) = (only("test:chat"), only(""));
    let (game_1, proxy_1) = server(dir.path(), 1, &formats, &address).await;
    let (game_2, proxy_2) = server(dir.path(), 2, &none, &address).await;
    let mut ann = arrive(&proxy_1, "Ann", "[gold][Ann]").await;
    let mut bob = arrive(&proxy_2, "Bob", "<Bob>").await;
    // Bob's arrival line crosses too, at any time until it is read here.
    hears(&mut ann, "<Bob> here").await;

    ann.say("over there?").await.unwrap();
    hears(&mut ann, "[gold][Ann] over there?").await;
    hears(&mut bob, "[gold][Ann] over there?").await;
    bob.say("yes").await.unwrap();
    assert_eq!(hears(&mut ann, "<Bob> yes").await, ["<Bob> yes"]);
    assert_eq!(hears(&mut bob, "<Bob> yes").await, ["<Bob> yes"]);

    // `mumble` makes the plugin pick who reads it, so it stays; the next line
    // passes it.
    let mut dan = arrive(&proxy_1, "Dan", "[gold][Dan]").await;
    ann.say("mumble").await.unwrap();
    hears(&mut dan, "<Ann> mumble").await;
    ann.say("after").await.unwrap();
    let heard = hears(&mut bob, "[gold][Ann] after").await;
    assert!(!heard.iter().any(|l| l.ends_with("mumble")), "{heard:?}");

    // Without the service, chat goes on within each instance and is not sent later.
    service.shutdown().await;
    linked_to_service(&game_1, false).await;
    linked_to_service(&game_2, false).await;
    ann.say("alone").await.unwrap();
    hears(&mut ann, "[gold][Ann] alone").await;
    let service = Service::start(&service_config(dir.path(), &address))
        .await
        .unwrap();
    linked_to_service(&game_1, true).await;
    linked_to_service(&game_2, true).await;
    // A game instance is linked a moment before the service instance sends it
    // chat, so a line can still miss it.
    let started = Instant::now();
    let heard = loop {
        ann.say("back").await.unwrap();
        let said = seen(&mut bob, 800).await;
        if said.contains(&Seen::Message("[gold][Ann] back".to_owned())) {
            break said;
        }
        assert!(started.elapsed() < WAIT, "no line comes back: {said:?}");
    };
    assert!(!format!("{heard:?}").contains("alone"), "{heard:?}");

    proxy_1.shutdown().await;
    proxy_2.shutdown().await;
    game_1.shutdown().await;
    game_2.shutdown().await;
    service.shutdown().await;
}

/// The next message that the client reads that says `part`.
async fn reads(client: &mut TestClient, part: &str) -> String {
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < WAIT, "no {part:?}");
        if let Some(Seen::Message(said)) = client.next_seen(Duration::from_secs(1)).await.unwrap()
            && said.contains(part)
        {
            return said;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn private_messages_reach_a_player_of_another_game_instance() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let address = service.local_addr().to_string();
    let none = only("");
    let (game_1, proxy_1) = server(dir.path(), 1, &none, &address).await;
    let (game_2, proxy_2) = server(dir.path(), 2, &none, &address).await;
    let mut ann = join(proxy_1.local_addr(), "Ann").await;
    let mut bob = join(proxy_2.local_addr(), "Bob").await;

    // The names reach the service instance a tick after a join.
    let started = Instant::now();
    loop {
        ann.command("msg bob psst").await.unwrap();
        let answer = reads(&mut ann, "o").await;
        if answer == "You whisper to Bob: psst" {
            break;
        }
        assert!(started.elapsed() < WAIT, "{answer}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        reads(&mut bob, "whispers").await,
        "Ann whispers to you: psst"
    );

    ann.command("msg Nobody hello").await.unwrap();
    assert_eq!(reads(&mut ann, "No player").await, "No player was found");

    // Without the service instance, a player elsewhere is not found.
    service.shutdown().await;
    linked_to_service(&game_1, false).await;
    ann.command("tell Bob still there?").await.unwrap();
    assert_eq!(reads(&mut ann, "No player").await, "No player was found");

    proxy_1.shutdown().await;
    proxy_2.shutdown().await;
    game_1.shutdown().await;
    game_2.shutdown().await;
}
