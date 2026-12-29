//! A plugin places a cushion that the world keeps: clients see its colour, a hit and a use
//! reach the plugin, a player sits on it and the plugin removes it (ADR-2616).

use super::any_mount::{carries, enter, reads};
use super::made::run;
use crate::common;

use common::building::{start_plugins, world};
use common::plugins;
use common::worlds::{entity_kind, seen};
use orewyn::tools::testclient::protocol::generated::types::{
    DyeColor, EntityDataValue, InteractionHand,
};
use orewyn::tools::testclient::{ShownEntity, TestClient};

/// The entity data index of the colour of a cushion.
const COLOR: u8 = 8;

/// The one cushion that the client shows, once it shows one.
async fn cushion(client: &mut TestClient) -> (i32, ShownEntity) {
    let kind = entity_kind("cushion");
    for _ in 0..300 {
        let id = client.entity_of_kind(kind);
        if let Some(found) = client.entities().find(|e| e.kind == kind) {
            return (id.unwrap(), found.clone());
        }
        seen(client, 100).await;
    }
    panic!("no cushion: {:#?}", common::logs::lines());
}

fn assert_red(cushion: &ShownEntity) {
    assert_eq!(cushion.position, (2.5, 63.0, -1.5));
    let red = EntityDataValue::DyeColor {
        value: DyeColor::Red,
    };
    assert_eq!(cushion.metadata.get(&COLOR), Some(&red), "{cushion:?}");
}

#[tokio::test]
async fn a_plugin_places_a_cushion_that_is_reached_sat_on_kept_and_removed() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_entities");
    let config = world("creative", 0.5, Some(&tmp.path().join("world")));
    let instance = start_plugins(&dir, &config).await;
    let (mut ann, own) = enter(&instance, "Ann").await;
    run(&mut ann, "cushion place", "cushioned").await;
    let (placed, shown) = cushion(&mut ann).await;
    assert_red(&shown);

    let said = run(&mut ann, "cushion list", "cushions done").await;
    let named = said.iter().find(|m| m.ends_with("Some(Red)")).unwrap();
    let uuid = named.split(' ').nth(1).unwrap().to_owned();

    ann.use_entity(placed, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.attack(placed).await.unwrap();
    let used = format!("use cushion {uuid}");
    let hit = format!("attack cushion {uuid}");
    let heard = run(&mut ann, "cushion list", &hit).await;
    assert!(heard.contains(&used), "{heard:?}");

    let sit = "board Ann cushion";
    carries(&instance, &mut ann, sit, placed, &[own]).await;
    // Not a selector's entity, so the seat is `?`.
    let seated = ["Ann in orewyn:world on ? with []"];
    reads(&instance, &mut ann, "riding Ann", &seated).await;
    let off = "any dismount Ann";
    carries(&instance, &mut ann, off, placed, &[]).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start_plugins(&dir, &config).await;
    let (mut ann, own) = enter(&instance, "Ann").await;
    let (kept, shown) = cushion(&mut ann).await;
    assert_red(&shown);
    carries(&instance, &mut ann, sit, kept, &[own]).await;
    run(&mut ann, "cushion remove", "cushions done").await;
    // The client drops its seat with the entity; the instance takes the rider off too.
    let alone = ["Ann in orewyn:world on - with []"];
    reads(&instance, &mut ann, "riding Ann", &alone).await;
    for _ in 0..300 {
        if ann.entity_of_kind(entity_kind("cushion")).is_none() {
            break;
        }
        seen(&mut ann, 100).await;
    }
    assert_eq!(ann.entity_of_kind(entity_kind("cushion")), None);
    instance.shutdown().await;
}
