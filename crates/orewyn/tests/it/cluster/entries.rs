//! The registry entries that each game instance adds, as a player of a proxy gets them
//! ([ADR-2615](../../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)).

use crate::common::clock;
use orewyn::clock::SystemClock;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use orewyn::config::Cluster;
use orewyn::instance::{Instance, Proxy, protocol};
use orewyn::net::link::{Role, certs};
use orewyn::tools::testclient::{Configured, Seen, TestClient};

use super::configs::proxy_config;
use super::messages::{WAIT, linked_games, start_game, start_proxy};
use super::switch::ask;
use crate::common;
use common::answers::until_client;
use common::folders::pack_meta;
use common::lists::{Lists, may, offline};
use common::logs;

/// The `name` of a game instance, and the lines of its world table: a saved world with a
/// pack that adds the instrument `t:<pack>` to the tag `t:all`.
fn packed(world: &Path, pack: &str) -> String {
    pack_meta(world, "p");
    let data = world.join("datapacks/p/data/t");
    std::fs::create_dir_all(data.join("instrument")).unwrap();
    std::fs::create_dir_all(data.join("tags/instrument")).unwrap();
    let song = r#"{"sound_event": "minecraft:music_disc.11", "use_duration": 1.0,
        "range": 9.0, "description": {"translate": "t.a"}}"#;
    std::fs::write(data.join(format!("instrument/{pack}.json")), song).unwrap();
    let tag = format!(r#"{{"values": ["t:{pack}"]}}"#);
    std::fs::write(data.join("tags/instrument/all.json"), tag).unwrap();
    format!(
        "storage = \"vanilla:anvil\"\npath = {:?}\n",
        world.display()
    )
}

/// The game instances `game-1` and on of a new cluster, each with a pack of its own, and the
/// lines of its `cluster.games`.
async fn games(dir: &Path, extra: &str, worlds: &[String]) -> (Vec<Instance>, String) {
    certs::create_ca(dir, &SystemClock).unwrap();
    certs::issue(
        dir,
        &"proxy-1".parse().unwrap(),
        Role::Proxy,
        1,
        &SystemClock,
    )
    .unwrap();
    let (mut games, mut addresses) = (Vec::new(), String::new());
    for (n, world) in worlds.iter().enumerate() {
        let name = format!("game-{}", n + 1);
        certs::issue(dir, &name.parse().unwrap(), Role::Game, 1, &SystemClock).unwrap();
        let game = start_game(dir, &name, extra, "", world).await;
        writeln!(addresses, "{name} = \"{}\"", game.local_addr()).unwrap();
        games.push(game);
    }
    (games, addresses)
}

/// Fails unless the client got `t:<name>` as the one added instrument, with its data and
/// in the tag.
fn has_only(seen: &Configured, name: &str) {
    let registry = "minecraft:instrument";
    let (_, entries) = seen.entries.iter().find(|(r, _)| r == registry).unwrap();
    let added: Vec<_> = entries.iter().filter(|(_, data)| data.is_some()).collect();
    assert_eq!(added.len(), 1, "{added:?}");
    assert_eq!(added[0].0, format!("t:{name}"));
    assert_eq!(entries.last().unwrap().0, added[0].0);
    let (_, tags) = seen.tags.iter().find(|(r, _)| r == registry).unwrap();
    let (_, all) = tags.iter().find(|(t, _)| t == "t:all").unwrap();
    assert_eq!(all, &[i32::try_from(entries.len() - 1).unwrap()]);
}

/// Logs in and configures. A game instance that just started takes no identity for a few
/// seconds, so the first tries may fail.
async fn configured(proxy: &Proxy) -> (TestClient, Configured) {
    configured_as(proxy, "Ann").await
}

async fn configured_as(proxy: &Proxy, name: &str) -> (TestClient, Configured) {
    let started = clock::now();
    loop {
        let mut client = TestClient::connect(proxy.local_addr()).await.unwrap();
        if client.login(name, |_, _| {}).await.is_ok()
            && let Ok(seen) = client.configure(None).await
        {
            return (client, seen);
        }
        assert!(clock::since(started) < WAIT, "no login");
        clock::sleep(Duration::from_millis(200)).await;
    }
}

async fn switch(client: &mut TestClient, command: &str) -> Configured {
    ask(client, command, |seen| *seen == Seen::Reconfigure).await;
    client.reconfigure_seeing().await.unwrap().0
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_of_a_proxy_gets_the_entries_of_the_instance_that_they_are_on() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("entries");
    let folders = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let worlds = [
        packed(folders[0].path(), "one"),
        packed(folders[1].path(), "two"),
    ];
    let (games, addresses) = games(dir.path(), &offline(&ops, ""), &worlds).await;
    let proxy = start_proxy(dir.path(), "proxy-1", &addresses, &ops.toml()).await;
    linked_games(&proxy, 2).await;
    let (mut ann, first) = configured(&proxy).await;
    has_only(&first, "one");
    ann.join().await.unwrap();
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");

    has_only(&switch(&mut ann, "instance game-2").await, "two");
    has_only(&switch(&mut ann, "instance game-1").await, "one");

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_instance_with_added_entries_refuses_a_proxy_of_an_older_link() {
    logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("entries-old");
    let folder = tempfile::tempdir().unwrap();
    let worlds = [packed(folder.path(), "one")];
    let (games, addresses) = games(dir.path(), &offline(&ops, ""), &worlds).await;
    // A proxy of the last release speaks no later link version than the oldest one.
    let mut config = proxy_config(dir.path(), "proxy-1", &addresses, "", "");
    let Cluster::Proxy { member, .. } = &mut config.cluster else {
        panic!("not a proxy");
    };
    member.link_version = Some(protocol::OLDEST.0);
    let proxy = Proxy::start(&config).await.unwrap();
    let started = clock::now();
    while !logs::has_line(&["link lost", "upgrade the proxy"]) {
        assert!(clock::since(started) < WAIT, "{:#?}", logs::lines());
        clock::sleep(Duration::from_millis(30)).await;
    }
    assert!(proxy.linked().borrow().is_empty());
    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_config_of_a_proxy_sets_the_level_of_instance() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("instance-level");
    let folder = tempfile::tempdir().unwrap();
    let worlds = [packed(folder.path(), "one")];
    let (games, addresses) = games(dir.path(), &offline(&ops, ""), &worlds).await;
    let level = "commands.permissions = { \"orewyn:command.instance\" = 0 }\n";
    let config = format!("{}{level}", ops.toml());
    let proxy = start_proxy(dir.path(), "proxy-1", &addresses, &config).await;
    linked_games(&proxy, 1).await;
    // Cat is no operator.
    let (mut cat, _) = configured_as(&proxy, "Cat").await;
    cat.join().await.unwrap();
    until_client(&mut cat, |c| may(c, "instance")).await;
    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
