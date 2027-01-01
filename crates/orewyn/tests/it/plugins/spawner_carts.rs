//! A plugin runs the spawner of a spawner minecart, which the core only keeps (issue #3620).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{item, joined, start_plugins, world};
use crate::common::mobs::dropped;
use crate::common::plugins::{self, Dir};
use crate::common::scene;
use crate::common::worlds::{entity_kind, join, messages_until, others_until};

fn package() -> Dir {
    scene::add(plugins::package_of("orewyn_test_entities"))
}

/// Where an entity of the type `wanted` appeared.
fn appeared(got: &[Other], wanted: &str) -> Option<(f64, f64, f64)> {
    let wanted = entity_kind(wanted);
    got.iter().find_map(|o| match o {
        Other::Spawned { kind, position, .. } if *kind == wanted => Some(*position),
        _ => None,
    })
}

/// A spawner minecart on a rail at 2 63 2, which Ann sees.
async fn placed(instance: &Instance) -> TestClient {
    scene::block(instance, [2, 63, 2], "rail");
    let mut ann = joined(instance, "Ann").await;
    ann.command("spawner-cart place").await.unwrap();
    others_until(&mut ann, |got| appeared(got, "spawner_minecart").is_some()).await;
    ann
}

#[tokio::test]
async fn a_plugin_runs_the_spawner_of_a_spawner_minecart_that_the_world_keeps() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(&dir.path().join("world")));
    let plugins_dir = package();
    let start = || start_plugins(&plugins_dir, &extra);

    let instance = start().await;
    let mut ann = placed(&instance).await;
    ann.command("spawner-cart arm").await.unwrap();
    messages_until(&mut ann, "armed", Duration::from_secs(5)).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start().await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| appeared(got, "spawner_minecart").is_some()).await;
    let (x, _, z) = appeared(&got, "spawner_minecart").unwrap();
    assert_eq!((x, z), (2.5, 2.5));
    ann.command("spawner-cart run").await.unwrap();
    others_until(&mut ann, |got| appeared(got, "husk").is_some()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_broken_spawner_minecart_leaves_a_plain_minecart() {
    let extra = world("creative", 0.5, None);
    let instance = start_plugins(&package(), &extra).await;
    let mut ann = placed(&instance).await;
    scene::block(&instance, [4, 63, 2], "tnt");
    scene::block(&instance, [4, 63, 3], "redstone_block");
    let plain = item("minecart");
    others_until(&mut ann, |got| dropped(got).contains(&plain)).await;
    instance.shutdown().await;
}
