//! `host:players` post effects: a plugin adds, removes, lists and clears them, the client gets
//! the list after each change, and the player's file keeps it (issue 2857).

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::plugins::{self, Dir};
use common::worlds::{join, seen, until};

/// An instance that keeps its players in `world`.
async fn start(world: &Path) -> (Dir, Instance) {
    let dir = plugins::package_of("orewyn_test_vitals");
    let config = format!(
        "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
         [worlds]\ndefault = \"orewyn:world\"\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\nspawn = [0.5, 64.0, 0.5]\nstorage = \"vanilla:anvil\"\n\
         path = {:?}\n",
        world.display()
    );
    let instance = plugins::start(&dir, &config).await;
    (dir, instance)
}

/// The lists of post effects in what the client saw.
fn lists(seen: &[Seen]) -> Vec<Vec<&str>> {
    let lists = seen.iter().filter_map(|s| match s {
        Seen::PostEffects(effects) => Some(effects.iter().map(String::as_str).collect()),
        _ => None,
    });
    lists.collect()
}

/// What the client sees until it was told a list of post effects.
async fn told(client: &mut TestClient) -> Vec<Seen> {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    until(client, read, |got| !lists(got).is_empty()).await
}

/// Runs `/body what` and returns the first list that the client is told after it.
async fn after(client: &mut TestClient, what: &str) -> Vec<String> {
    client.command(&format!("body {what}")).await.unwrap();
    let got = told(client).await;
    let first = lists(&got)
        .first()
        .map(|l| l.iter().map(|e| (*e).to_owned()).collect());
    first.unwrap_or_else(|| panic!("no post effects after {what}: {got:?}"))
}

/// The reply to `/body what`, and whether the client was told a list with it.
async fn reply(client: &mut TestClient, what: &str) -> (String, bool) {
    client.command(&format!("body {what}")).await.unwrap();
    let got = seen(client, 700).await;
    let said = got.iter().rev().find_map(|s| match s {
        Seen::Message(m) if !m.starts_with("done ") || m.ends_with(what) => Some(m.clone()),
        _ => None,
    });
    let said = said.unwrap_or_else(|| panic!("no reply to {what}: {got:?}"));
    (said, !lists(&got).is_empty())
}

#[tokio::test]
async fn a_client_gets_the_post_effects_after_each_change_and_keeps_them() {
    let save = tempfile::tempdir().unwrap();
    let world = save.path().join("world");
    let (_dir, instance) = start(&world).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // As vanilla: each join says what is on the screen, also when nothing is.
    let got = told(&mut ann).await;
    assert_eq!(lists(&got), [Vec::<&str>::new()], "{got:?}");

    assert_eq!(after(&mut ann, "blur").await, ["minecraft:blur"]);
    let both = ["minecraft:blur", "minecraft:creeper"];
    assert_eq!(after(&mut ann, "creeper").await, both);
    // One that is on the screen changes nothing.
    assert_eq!(
        reply(&mut ann, "blur").await,
        ("done blur".to_owned(), false)
    );
    let listed = "effects minecraft:blur minecraft:creeper".to_owned();
    assert_eq!(reply(&mut ann, "effects").await.0, listed);
    let (refused, sent) = reply(&mut ann, "unnamed").await;
    assert!(refused.contains("namespace:path") && !sent, "{refused}");
    assert_eq!(after(&mut ann, "unblur").await, ["minecraft:creeper"]);

    // They stay over a death.
    ann.command("body kill").await.unwrap();
    seen(&mut ann, 700).await;
    ann.respawn().await.unwrap();
    let got = told(&mut ann).await;
    assert_eq!(lists(&got), [["minecraft:creeper"]], "{got:?}");

    drop(ann);
    instance.shutdown().await;

    let (_dir, instance) = start(&world).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = told(&mut ann).await;
    assert_eq!(lists(&got), [["minecraft:creeper"]], "{got:?}");
    assert_eq!(after(&mut ann, "unveil").await, Vec::<String>::new());
    instance.shutdown().await;
}
