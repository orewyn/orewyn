//! A spectator views through an entity, follows it, goes back with sneak, and goes to
//! entities with the spectator menu and `/spectate` (ADR i0417).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::lists::{Lists, offline};
use common::worlds::{join, message, seen};
use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Other, Seen, TestClient};
use std::time::Duration;
use uuid::Uuid;

const WORLD: &str = "orewyn:lobby";
/// A void world of spectators, whose regions reach 2 chunks around a player, and another one.
/// Bob does not answer keep-alives while only Ann is read, so the timeout is long.
const WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 60000\n\
    [regions]\nsimulation-distance-chunks = 2\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"spectator\"\n\
    [worlds.\"orewyn:other\"]\nspawn = [0.5, 80.0, 0.5]\ngame-mode = \"survival\"\n";

fn put(instance: &Instance, uuid: Uuid, x: f64) {
    instance.entity(EntityOp::Move {
        uuid,
        position: [x, 64.0, 0.5],
        rotation: [0.0; 2],
        on_ground: false,
    });
}

fn stand(instance: &Instance, number: u128, x: f64) -> Uuid {
    let uuid = Uuid::from_u128(number);
    instance.entity(EntityOp::Spawn {
        world: WORLD.into(),
        uuid,
        kind: "armor_stand".into(),
        data: 0,
        position: [x, 64.0, 0.5],
    });
    uuid
}

async fn others(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// The entity ID that the client was shown the UUID with.
fn id_of(of: &[Other], uuid: Uuid) -> i32 {
    of.iter()
        .find_map(|o| match o {
            Other::Spawned { id, uuid: u, .. } if *u == uuid => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{uuid} was not shown: {of:?}"))
}

fn cameras(of: &[Seen]) -> Vec<i32> {
    of.iter()
        .filter_map(|s| match s {
            Seen::Camera(id) => Some(*id),
            _ => None,
        })
        .collect()
}

fn teleports(of: &[Seen]) -> Vec<(f64, f64, f64)> {
    of.iter()
        .filter_map(|s| match s {
            Seen::Teleport { position, .. } => Some(*position),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_click_views_through_an_entity_across_regions_until_sneak() {
    let lists = Lists::new("spectate-click");
    let instance = common::start(&offline(&lists, WORLDS)).await;
    let (mut ann, joined) = join(&instance, "Ann").await;
    let (_bob, _) = join(&instance, "Bob").await;
    let near = stand(&instance, 1, 2.5);
    let got = others(&mut ann, 600).await;
    let target = id_of(&got, near);

    ann.spectate(target).await.unwrap();
    let got = seen(&mut ann, 600).await;
    assert_eq!(cameras(&got), [target], "{got:?}");
    assert_eq!(teleports(&got), [(2.5, 64.0, 0.5)], "{got:?}");

    // Far from Bob's region, a step at a time: the spectator's chunks and view follow.
    for step in 1..=30 {
        put(&instance, near, 2.5 + f64::from(step) * 10.0);
        others(&mut ann, 60).await;
    }
    let far = stand(&instance, 2, 305.5);
    let got = others(&mut ann, 1000).await;
    id_of(&got, far);

    ann.sneak(true).await.unwrap();
    let got = seen(&mut ann, 600).await;
    assert_eq!(cameras(&got), [joined.entity_id], "{got:?}");
    assert_eq!(teleports(&got), [(302.5, 64.0, 0.5)], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_far_click_and_a_player_who_is_no_spectator_change_nothing() {
    let lists = Lists::new("spectate-far");
    let instance = common::start(&offline(&lists, WORLDS)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let far = stand(&instance, 1, 20.5);
    let got = others(&mut ann, 600).await;
    let far = id_of(&got, far);
    ann.spectate(far).await.unwrap();
    let got = seen(&mut ann, 400).await;
    assert!(cameras(&got).is_empty(), "{got:?}");

    let near = stand(&instance, 2, 2.5);
    let got = others(&mut ann, 600).await;
    let near = id_of(&got, near);
    instance.command("gamemode adventure Ann");
    seen(&mut ann, 400).await;
    ann.spectate(near).await.unwrap();
    ann.teleport_to_entity(Uuid::from_u128(1)).await.unwrap();
    let got = seen(&mut ann, 400).await;
    assert!(
        cameras(&got).is_empty() && teleports(&got).is_empty(),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn the_menu_goes_to_a_player_and_spectate_views_from_another_world() {
    let lists = Lists::new("spectate-menu");
    let instance = common::start(&offline(&lists, WORLDS)).await;
    let (mut ann, joined) = join(&instance, "Ann").await;
    let (mut bob, bobs) = join(&instance, "Bob").await;
    instance.command("tp Bob 200 70 4");
    seen(&mut bob, 400).await;
    seen(&mut ann, 400).await;

    ann.teleport_to_entity(offline_uuid("Bob")).await.unwrap();
    let got = seen(&mut ann, 600).await;
    assert_eq!(teleports(&got), [(200.0, 70.0, 4.0)], "{got:?}");

    instance.command("tp Ann 0 64 0");
    instance.command("spectate Bob Ann");
    let got = seen(&mut ann, 1500).await;
    assert_eq!(cameras(&got), [bobs.entity_id], "{got:?}");

    // A teleport gives the view back.
    instance.command("tp Ann 0 64 0");
    let got = seen(&mut ann, 600).await;
    assert_eq!(cameras(&got), [joined.entity_id], "{got:?}");

    // Ann is an operator and types the command.
    ann.command("spectate Bob").await.unwrap();
    let got = seen(&mut ann, 1500).await;
    assert_eq!(cameras(&got), [bobs.entity_id], "{got:?}");
    ann.command("spectate").await.unwrap();
    let got = seen(&mut ann, 600).await;
    assert_eq!(cameras(&got), [joined.entity_id], "{got:?}");
    assert!(got.contains(&message("No longer spectating")), "{got:?}");
    ann.command("spectate Ann").await.unwrap();
    let got = seen(&mut ann, 600).await;
    assert!(
        got.contains(&message("Cannot spectate yourself")),
        "{got:?}"
    );

    // To another world, whose players are in survival: Ann stays a spectator.
    let away = Uuid::from_u128(9);
    instance.entity(EntityOp::Spawn {
        world: "orewyn:other".into(),
        uuid: away,
        kind: "armor_stand".into(),
        data: 0,
        position: [3.5, 80.0, 0.5],
    });
    seen(&mut ann, 400).await;
    ann.command(&format!("spectate {away}")).await.unwrap();
    let got = seen(&mut ann, 1500).await;
    assert!(
        got.iter().any(|s| matches!(s, Seen::Respawn { .. })),
        "{got:?}"
    );
    let modes = got.iter().filter_map(|s| match s {
        Seen::GameMode(mode) => Some(*mode),
        _ => None,
    });
    assert_eq!(modes.collect::<Vec<_>>().last(), Some(&3), "{got:?}");
    assert_eq!(cameras(&got).len(), 1, "{got:?}");
    ann.command("spectate").await.unwrap();
    seen(&mut ann, 600).await;
    ann.teleport_to_entity(offline_uuid("Bob")).await.unwrap();
    seen(&mut ann, 1500).await;

    // Leaving spectator mode gives the view back too.
    ann.command("spectate Bob").await.unwrap();
    seen(&mut ann, 1500).await;
    instance.command("gamemode survival Ann");
    let got = seen(&mut ann, 800).await;
    assert_eq!(cameras(&got), [joined.entity_id], "{got:?}");
    instance.shutdown().await;
}
