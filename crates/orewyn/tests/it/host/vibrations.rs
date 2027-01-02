//! `host:vibrations`: a plugin listens at a block and at a mob and hears what Ann does with
//! vanilla's frequency and delay, unless she sneaks or wool keeps it quiet, and Ann sees
//! the vibration fly.

use crate::common::clock::count_ticks;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{HOTBAR, dig, item, joined, place, providers, seen_until_ack, world};
use crate::common::mobs::spawned;
use crate::common::movement::PATIENCE;
use crate::common::worlds::{messages_until, nothing_for, others_until, until};
use crate::common::{logs, plugins};
mod glide;
mod teleport;

/// The directory of the package is last: the instance unloads a plugin whose package goes.
async fn start() -> (Instance, TestClient, plugins::Dir) {
    logs::capture();
    let dir = plugins::package_of("orewyn_test_vibrations");
    let config = world("creative", 0.5, None)
        .replace("generator", "physics = \"vanilla:physics\"\ngenerator");
    let config = plugins::config(&dir, &config);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    ann.command("listen").await.unwrap();
    // The listeners are set in the tick that spawns the stand, before anyone sees it.
    let stand = |got: &[Other]| spawned(got, "armor_stand") > 0;
    let got = others_until(&mut ann, stand).await;
    assert!(stand(&got), "{:#?}", logs::lines());
    (instance, ann, dir)
}

/// What the plugin told of what it heard.
fn heard(got: &[Seen]) -> Vec<String> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Message(m) => m.strip_prefix("heard ").map(str::to_owned),
            _ => None,
        })
        .collect()
}

fn particles(got: &[Seen]) -> Vec<&str> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Particles(p, ..) if p.starts_with("Vibration") => Some(p.as_str()),
            _ => None,
        })
        .collect()
}

/// Whether the client is told or shown a vibration.
fn vibration(s: &Seen) -> bool {
    matches!(s, Seen::Message(m) if m.starts_with("heard "))
        || matches!(s, Seen::Particles(p, ..) if p.starts_with("Vibration"))
}

/// Waits until something heard, in `got` or after it, starts with each of `wanted`.
async fn hearing(ann: &mut TestClient, mut got: Vec<Seen>, wanted: &[&str]) -> Vec<Seen> {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let all = |more: &[Seen]| {
        let told = [heard(&got), heard(more)].concat();
        wanted.iter().all(|w| told.iter().any(|h| h.starts_with(w)))
    };
    let more = until(ann, read, all).await;
    got.extend(more);
    let told = heard(&got);
    let came = |w: &&str| told.iter().any(|h| h.starts_with(w));
    assert!(wanted.iter().all(came), "{told:?} {:#?}", logs::lines());
    got
}

/// Walks east along the line z = 0.5 in quarter blocks. It returns once the instance took
/// every move: it takes a player's packets in order, so it answers `list` after them.
async fn walk(ann: &mut TestClient, from: f64, quarters: u8) -> Vec<Seen> {
    for i in 1..=quarters {
        let x = from + f64::from(i) * 0.25;
        ann.move_to(x, 63.0, 0.5).await.unwrap();
    }
    ann.command("list").await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let listed = |got: &[Seen]| {
        let names_ann = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("Ann"));
        got.iter().any(names_ann)
    };
    let got = until(ann, read, listed).await;
    assert!(listed(&got), "{got:?}");
    got
}

#[tokio::test]
async fn steps_and_landings_reach_those_in_range_unless_she_sneaks() {
    let (instance, mut ann, _dir) = start().await;
    // She has not moved yet, so her first move lands: not a move of the walk.
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    hearing(&mut ann, Vec::new(), &["1 HitGround", "2 HitGround"]).await;
    let got = walk(&mut ann, 0.5, 8).await;
    let got = hearing(&mut ann, got, &["1 Step 1 from", "2 Step"]).await;
    let told = heard(&got);
    assert!(
        told.iter()
            .any(|h| h.starts_with("1 Step 1 from") && h.ends_with("by player")),
        "{told:?} {:#?}",
        logs::lines()
    );
    assert!(told.iter().all(|h| !h.starts_with("3 ")), "{told:?}");
    let shown = particles(&got);
    assert!(
        shown
            .iter()
            .any(|p| p.contains("Block") && p.contains("arrival_in_ticks")),
        "{shown:?}"
    );
    let far = |s: &Seen| matches!(s, Seen::Message(m) if m.starts_with("heard 3 "));
    nothing_for(&mut ann, 1000, far).await;
    ann.move_in_air(2.5, 64.0, 0.5).await.unwrap();
    ann.move_to(2.5, 63.0, 0.5).await.unwrap();
    let wanted = ["1 HitGround 2 from 5", "2 HitGround"];
    let told = heard(&hearing(&mut ann, Vec::new(), &wanted).await);
    assert!(
        told.iter().any(|h| h.starts_with("1 HitGround 2 from 5")),
        "{told:?}"
    );

    ann.sneak(true).await.unwrap();
    let got = walk(&mut ann, 2.5, 8).await;
    assert_eq!(heard(&got), Vec::<String>::new(), "a sneaker is not heard");
    assert_eq!(particles(&got), Vec::<&str>::new());
    nothing_for(&mut ann, 1500, vibration).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_mob_hears_from_its_head_and_a_removed_listener_hears_nothing() {
    let (instance, mut ann, _dir) = start().await;
    ann.command("deaf").await.unwrap();
    let said = messages_until(&mut ann, "deaf", PATIENCE).await;
    assert_eq!(said.last().map(String::as_str), Some("deaf"), "{said:?}");
    place(&mut ann, "stone", [0, 62, 4], 1).await;
    let got = seen_until_ack(&mut ann, 1).await;
    let got = hearing(&mut ann, got, &["2 BlockPlace"]).await;
    let told = heard(&got);
    assert_eq!(
        told,
        ["2 BlockPlace 13 from 8 by player"],
        "{:#?}",
        logs::lines()
    );
    let shown = particles(&got);
    assert!(shown.iter().any(|p| p.contains("Entity")), "{shown:?}");
    nothing_for(&mut ann, 1500, vibration).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn blocks_and_chests_are_heard_and_wool_keeps_them_quiet() {
    let (instance, mut ann, _dir) = start().await;
    place(&mut ann, "stone", [3, 62, 2], 1).await;
    let got = seen_until_ack(&mut ann, 1).await;
    // Both listeners, so that neither is still busy with it at the next one.
    let got = hearing(&mut ann, got, &["1 BlockPlace 13", "2 BlockPlace"]).await;
    let told = heard(&got);
    assert!(
        told.iter().any(|h| h.starts_with("1 BlockPlace 13")),
        "{told:?}"
    );

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [3, 63, 2], 2).await;
    let got = seen_until_ack(&mut ann, 2).await;
    let got = hearing(&mut ann, got, &["1 BlockDestroy 12", "2 BlockDestroy"]).await;
    let told = heard(&got);
    assert!(
        told.iter().any(|h| h.starts_with("1 BlockDestroy 12")),
        "{told:?}"
    );

    place(&mut ann, "white_wool", [3, 62, 2], 3).await;
    let mut got = seen_until_ack(&mut ann, 3).await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [3, 63, 2], 4).await;
    got.extend(seen_until_ack(&mut ann, 4).await);
    assert_eq!(heard(&got), Vec::<String>::new(), "wool is quiet");
    nothing_for(&mut ann, 1500, vibration).await;

    place(&mut ann, "chest", [3, 62, -2], 5).await;
    let got = seen_until_ack(&mut ann, 5).await;
    hearing(&mut ann, got, &["1 BlockPlace", "2 BlockPlace"]).await;
    ann.set_creative_slot(HOTBAR, item("stick")).await.unwrap();
    ann.use_item_on([3, 63, -2], BlockFace::Up, 6)
        .await
        .unwrap();
    let got = seen_until_ack(&mut ann, 6).await;
    let got = hearing(&mut ann, got, &["1 ContainerOpen 10"]).await;
    let told = heard(&got);
    assert!(
        told.iter().any(|h| h.starts_with("1 ContainerOpen 10")),
        "{told:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_shot_and_its_landing_are_heard_and_wool_between_stops_them() {
    let (instance, mut ann, _dir) = start().await;
    ann.set_creative_slot(HOTBAR, item("snowball"))
        .await
        .unwrap();
    // Flat, so that it flies longer than the sound of the throw travels.
    ann.use_item(InteractionHand::MainHand, (-90.0, 0.0), 1)
        .await
        .unwrap();
    let wanted = [
        "1 ProjectileShoot 3",
        "1 ProjectileLand 2",
        "2 ProjectileShoot",
    ];
    let told = heard(&hearing(&mut ann, Vec::new(), &wanted).await);
    assert!(
        told.iter().any(|h| h.starts_with("1 ProjectileShoot 3")),
        "{told:?}"
    );
    assert!(
        told.iter().any(|h| h.starts_with("1 ProjectileLand 2")),
        "{told:?}"
    );

    // A wall of wool between Ann's side and the block's listener, but not before the mob.
    for (sequence, z) in (2..).zip(-1..=1) {
        place(&mut ann, "white_wool", [5, 62, z], sequence).await;
        seen_until_ack(&mut ann, sequence).await;
    }
    place(&mut ann, "stone", [2, 62, 1], 9).await;
    let got = seen_until_ack(&mut ann, 9).await;
    let got = hearing(&mut ann, got, &["2 BlockPlace"]).await;
    let told = heard(&got);
    assert!(told.iter().all(|h| !h.starts_with("1 ")), "{told:?}");
    assert!(
        told.iter().any(|h| h.starts_with("2 BlockPlace")),
        "{told:?}"
    );
    let near = |s: &Seen| matches!(s, Seen::Message(m) if m.starts_with("heard 1 "));
    nothing_for(&mut ann, 1000, near).await;
    instance.shutdown().await;
}
