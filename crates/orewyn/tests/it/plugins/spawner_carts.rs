//! A plugin runs the spawner of a spawner minecart, which the core only keeps, in a visit of
//! the block that the cart is in (issues #3620 and #3642, ADR-3642).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common::building::{item, joined, start_plugins, world};
use crate::common::mobs::{dropped, shown};
use crate::common::plugins::{self, Dir};
use crate::common::scene;
use crate::common::worlds::{
    entity_kind, fought_until, join, messages_until, none_in, others_until, stays,
};

fn package() -> Dir {
    scene::add(plugins::package_of("orewyn_test_spawner"))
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
    // The spawn rules are those of the worlds that move by `vanilla:physics`.
    let extra = format!(
        "{}physics = \"vanilla:physics\"\n",
        world("creative", 0.5, Some(&dir.path().join("world")))
    );
    let plugins_dir = package();
    let start = || start_plugins(&plugins_dir, &extra);

    let instance = start().await;
    let mut ann = placed(&instance).await;
    ann.command("spawner-cart arm").await.unwrap();
    messages_until(&mut ann, "armed", Duration::from_secs(5)).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start().await;
    scene::gamerule(&instance, "spawn_mobs", false);
    scene::gamerule(&instance, "advance_time", false);
    scene::time(&instance, 6000);
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| appeared(got, "spawner_minecart").is_some()).await;
    let (x, _, z) = appeared(&got, "spawner_minecart").unwrap();
    assert_eq!((x, z), (2.5, 2.5));
    // The light limits hold, as for a spawner block: the sky of noon is too bright.
    refused(&mut ann).await;
    stays(&mut ann, 500, |c| shown(c, "husk") == 0).await;
    scene::time(&instance, 18000);
    // The sky darkens at the next tick.
    stays(&mut ann, 500, |c| shown(c, "husk") == 0).await;
    ann.command("spawner-cart run").await.unwrap();
    fought_until(&mut ann, |heard| heard.iter().any(restarted)).await;
    stays(&mut ann, 500, |c| shown(c, "husk") == 1).await;
    // `MaxNearbyEntities` holds.
    refused(&mut ann).await;
    stays(&mut ann, 500, |c| shown(c, "husk") == 1).await;
    instance.shutdown().await;
}

fn restarted(heard: &Fought) -> bool {
    matches!(heard, Fought::SpawnerRestarted(_))
}

/// Runs the spawner of the cart once, and no delay starts again.
async fn refused(ann: &mut TestClient) {
    ann.command("spawner-cart run").await.unwrap();
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    none_in(ann, 1_000, read, restarted).await;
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
