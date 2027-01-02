//! `host:access`: a plugin reads and changes the operators, the bans and the whitelist
//! (`cargo xtask plugins` builds the plugin).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::lists::{Lists, refused, run, told};
use common::worlds::{join, message};

/// The reason of the disconnect that the client gets.
async fn dropped(client: &mut TestClient) -> String {
    while let Some(seen) = client.next_seen(Duration::from_secs(10)).await.unwrap() {
        if let Seen::Disconnected(why) = seen {
            return why;
        }
    }
    panic!("not disconnected");
}

async fn start(lists: &Lists) -> Instance {
    let dir = common::packages::package_of("orewyn_test_access");
    common::plugins::start(&dir, &lists.toml()).await
}

/// Runs a change and then reads the lists, which show it from the next tick.
async fn change(client: &mut TestClient, change: &str, shows: &str) {
    told(client, &format!("access {change}"), "done").await;
    let seen = run(client, "lists").await;
    assert!(seen.contains(&message(shows)), "{change}: {seen:?}");
}

#[tokio::test]
async fn a_plugin_changes_the_lists_as_the_commands_do() {
    let lists = Lists::new("plugin-access");
    let instance = start(&lists).await;
    let (mut ann, _) = join(&instance, "Ann").await;

    change(&mut ann, "promote Bob", "operators: Ann 4, Bob 4").await;
    assert!(lists.read("ops.json").contains("Bob"));
    change(&mut ann, "demote Bob", "operators: Ann 4").await;

    let (mut eve, _) = join(&instance, "Eve").await;
    change(
        &mut ann,
        "exile Eve grief",
        "bans: Eve grief by test:access",
    )
    .await;
    assert_eq!(dropped(&mut eve).await, "multiplayer.disconnect.banned");
    assert!(refused(&instance, "Eve").await.unwrap().contains("grief"));
    change(&mut ann, "forgive Eve", "bans: ").await;
    assert!(refused(&instance, "Eve").await.is_none());

    change(
        &mut ann,
        "exile-ip 203.0.113.9 bots",
        "addresses: 203.0.113.9 bots",
    )
    .await;
    assert!(lists.read("banned-ips.json").contains("203.0.113.9"));
    change(&mut ann, "forgive-ip 203.0.113.9", "addresses: ").await;

    change(&mut ann, "allow Ann", "whitelist: Ann").await;
    change(&mut ann, "on", "enforced: true").await;
    assert!(refused(&instance, "Cat").await.is_some());
    change(&mut ann, "off", "enforced: false").await;
    lists.write("whitelist.json", "[]");
    change(&mut ann, "reload", "whitelist: ").await;
    change(&mut ann, "allow Cat", "whitelist: Cat").await;
    change(&mut ann, "disallow Cat", "whitelist: ").await;

    let seen = run(&mut ann, "access forgive-ip nonsense").await;
    assert!(
        seen.contains(&message("that is not an address")),
        "{seen:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_address_of_a_player_who_is_online() {
    let lists = Lists::new("plugin-address");
    let instance = start(&lists).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    told(&mut ann, "address ann", "address: 127.0.0.1").await;
    told(&mut ann, "address Bob", "address: ").await;
    instance.shutdown().await;
}
