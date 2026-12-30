//! A spectator views through an entity, follows it, goes back with sneak, and goes to
//! entities with the spectator menu and `/spectate` (ADR-0323).

use crate::common;

use crate::entity_tracking::put;
use common::lists::{Lists, offline};
use common::worlds::{join, message, nothing_for, others_until, seen_until};
use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Other, Seen, TestClient};
use uuid::Uuid;

const WORLD: &str = "orewyn:lobby";
/// A void world of spectators, whose regions reach 2 chunks around a player, and another one.
/// Bob does not answer keep-alives while only Ann is read, so the timeout is long.
const WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 60000\n\
    [regions]\nsimulation-distance-chunks = 2\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"spectator\"\n\
    [worlds.\"orewyn:other\"]\nspawn = [0.5, 80.0, 0.5]\ngame-mode = \"survival\"\n";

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

/// The entity ID that the client is shown the UUID with, once it is.
async fn shown(client: &mut TestClient, uuid: Uuid) -> i32 {
    let id = |of: &[Other]| {
        of.iter().find_map(|o| match o {
            Other::Spawned { id, uuid: u, .. } if *u == uuid => Some(*id),
            _ => None,
        })
    };
    let got = others_until(client, |got| id(got).is_some()).await;
    id(&got).unwrap_or_else(|| panic!("{uuid} was not shown: {got:?}"))
}

/// Waits until the client sees an entity at `x`.
async fn reaches(client: &mut TestClient, x: f64) {
    let there = |o: &Other| {
        matches!(o, Other::Moved { position, .. } | Other::Spawned { position, .. }
            if (position.0 - x).abs() < 0.01)
    };
    let got = others_until(client, |got| got.iter().any(there)).await;
    assert!(got.iter().any(there), "{got:?}");
}

fn camera(s: &Seen) -> bool {
    matches!(s, Seen::Camera(_))
}

fn view_change(s: &Seen) -> bool {
    matches!(s, Seen::Camera(_) | Seen::Teleport { .. })
}

/// Waits until the client views through `id` and `done` holds, and then for nothing `wrong`.
async fn views(
    client: &mut TestClient,
    id: i32,
    done: impl Fn(&[Seen]) -> bool,
    wrong: impl Fn(&Seen) -> bool,
) -> Vec<Seen> {
    let got = seen_until(client, |_, got| cameras(got).contains(&id) && done(got)).await;
    assert_eq!(cameras(&got), [id], "{got:?}");
    nothing_for(client, 600, wrong).await;
    got
}

/// Types a command and waits for its answer: what the client did before has been handled.
async fn answered(client: &mut TestClient, command: &str, answer: &str) -> Vec<Seen> {
    client.command(command).await.unwrap();
    let answer = message(answer);
    seen_until(client, |_, got| got.contains(&answer)).await
}

pub(crate) fn cameras(of: &[Seen]) -> Vec<i32> {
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
async fn a_click_views_through_a_far_entity_until_sneak() {
    let lists = Lists::new("spectate-click");
    let instance = common::start(&offline(&lists, WORLDS)).await;
    let (mut ann, joined) = join(&instance, "Ann").await;
    let (_bob, _) = join(&instance, "Bob").await;
    let near = stand(&instance, 1, 2.5);
    let target = shown(&mut ann, near).await;

    ann.spectate(target).await.unwrap();
    let got = views(&mut ann, target, |_| true, view_change).await;
    assert_eq!(teleports(&got), [(2.5, 64.0, 0.5)], "{got:?}");

    // Far from Bob's region, a step at a time: the spectator's chunks and view follow.
    for step in 1..=30 {
        let x = 2.5 + f64::from(step) * 10.0;
        put(&instance, near, x);
        reaches(&mut ann, x).await;
    }
    let far = stand(&instance, 2, 305.5);
    shown(&mut ann, far).await;

    ann.sneak(true).await.unwrap();
    let moved = |got: &[Seen]| !teleports(got).is_empty();
    let got = views(&mut ann, joined.entity_id, moved, view_change).await;
    assert_eq!(teleports(&got), [(302.5, 64.0, 0.5)], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_far_click_and_a_player_who_is_no_spectator_change_nothing() {
    let lists = Lists::new("spectate-far");
    let instance = common::start(&offline(&lists, WORLDS)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let far = stand(&instance, 1, 20.5);
    let far = shown(&mut ann, far).await;
    ann.spectate(far).await.unwrap();
    let got = answered(&mut ann, "spectate Ann", "Cannot spectate yourself").await;
    assert!(cameras(&got).is_empty(), "{got:?}");
    nothing_for(&mut ann, 400, camera).await;

    let near = stand(&instance, 2, 2.5);
    let near = shown(&mut ann, near).await;
    instance.command("gamemode adventure Ann");
    seen_until(&mut ann, |_, got| got.contains(&Seen::GameMode(2))).await;
    ann.spectate(near).await.unwrap();
    ann.teleport_to_entity(Uuid::from_u128(1)).await.unwrap();
    let got = answered(&mut ann, "spectate Ann", "Cannot spectate yourself").await;
    assert!(
        cameras(&got).is_empty() && teleports(&got).is_empty(),
        "{got:?}"
    );
    nothing_for(&mut ann, 400, view_change).await;
    instance.shutdown().await;
}

/// Ann views an entity of another world, whose players are in survival: she stays a
/// spectator.
async fn to_another_world(instance: &Instance, ann: &mut TestClient) {
    let away = Uuid::from_u128(9);
    instance.entity(EntityOp::Spawn {
        world: "orewyn:other".into(),
        uuid: away,
        kind: "armor_stand".into(),
        data: 0,
        position: [3.5, 80.0, 0.5],
    });
    // Ann is where Bob is. Once she sees this one, the one before it is there too.
    let marker = stand(instance, 10, 201.5);
    shown(ann, marker).await;
    ann.command(&format!("spectate {away}")).await.unwrap();
    let got = seen_until(ann, |_, got| !cameras(got).is_empty()).await;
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
    let changed = |s: &Seen| camera(s) || matches!(s, Seen::GameMode(mode) if *mode != 3);
    nothing_for(ann, 600, changed).await;
}

#[tokio::test]
async fn the_menu_goes_to_a_player_and_spectate_views_from_another_world() {
    let lists = Lists::new("spectate-menu");
    let instance = common::start(&offline(&lists, WORLDS)).await;
    let (mut ann, joined) = join(&instance, "Ann").await;
    let (mut bob, bobs) = join(&instance, "Bob").await;
    instance.command("tp Bob 200 70 4");
    let bob_at = (200.5, 70.0, 4.5);
    seen_until(&mut bob, |_, got| teleports(got).contains(&bob_at)).await;

    ann.teleport_to_entity(offline_uuid("Bob")).await.unwrap();
    let got = seen_until(&mut ann, |_, got| !teleports(got).is_empty()).await;
    assert_eq!(teleports(&got), [bob_at], "{got:?}");
    let teleport = |s: &Seen| matches!(s, Seen::Teleport { .. });
    nothing_for(&mut ann, 600, teleport).await;

    instance.command("tp Ann 0 64 0");
    instance.command("spectate Bob Ann");
    views(&mut ann, bobs.entity_id, |_| true, camera).await;

    // A teleport gives the view back.
    instance.command("tp Ann 0 64 0");
    let moved = |got: &[Seen]| !teleports(got).is_empty();
    views(&mut ann, joined.entity_id, moved, camera).await;

    // Ann is an operator and types the command.
    ann.command("spectate Bob").await.unwrap();
    views(&mut ann, bobs.entity_id, |_| true, camera).await;
    ann.command("spectate").await.unwrap();
    let done = message("No longer spectating");
    let got = views(
        &mut ann,
        joined.entity_id,
        |got| got.contains(&done),
        camera,
    )
    .await;
    assert!(got.contains(&done), "{got:?}");
    let got = answered(&mut ann, "spectate Ann", "Cannot spectate yourself").await;
    assert!(
        got.contains(&message("Cannot spectate yourself")),
        "{got:?}"
    );

    to_another_world(&instance, &mut ann).await;
    answered(&mut ann, "spectate", "No longer spectating").await;
    ann.teleport_to_entity(offline_uuid("Bob")).await.unwrap();
    let back = |s: &Seen| matches!(s, Seen::Respawn { .. });
    seen_until(&mut ann, |_, got| got.iter().any(back)).await;

    // Leaving spectator mode gives the view back too.
    ann.command("spectate Bob").await.unwrap();
    let viewed = Seen::Camera(bobs.entity_id);
    seen_until(&mut ann, |_, got| got.contains(&viewed)).await;
    instance.command("gamemode survival Ann");
    views(&mut ann, joined.entity_id, |_| true, camera).await;
    instance.shutdown().await;
}
