//! `host:entities/any` and `/tag` act on minecarts, boats and placed entities (ADR-2769).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{HOTBAR, item, start_plugins, world};
use crate::common::plugins;
use crate::common::setups::with_mobs;
use crate::common::worlds::{entity_kind, seen};
use crate::placed_entities::put;
use crate::plugins::any_mount::enter;
use crate::plugins::chunked_riders::id_of;

const KINDS: [&str; 3] = ["armor_stand", "minecart", "oak_boat"];

/// Runs `line` until `ann` is told `wanted`: a read sees the last tick.
async fn told(instance: &Instance, ann: &mut TestClient, line: &str, wanted: &str) {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut heard = Vec::new();
    loop {
        instance.command(line);
        let got = ann.seen_for(Duration::from_millis(200)).await.unwrap();
        heard.extend(got.into_iter().filter_map(|s| match s {
            Seen::Message(m) => Some(m),
            _ => None,
        }));
        if heard.iter().any(|m| m == wanted) {
            return;
        }
        assert!(
            clock::now() < deadline,
            "{line}: wanted {wanted:?}, heard {heard:?}"
        );
    }
}

/// Asks what a player is told of the placed stand until it is `wanted`.
async fn reads_stand(ann: &mut TestClient, wanted: &str) {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        ann.command("stand placed").await.unwrap();
        let got = ann.seen_for(Duration::from_millis(200)).await.unwrap();
        if got
            .iter()
            .any(|s| matches!(s, Seen::Message(m) if m == wanted))
        {
            return;
        }
        assert!(clock::now() < deadline, "wanted {wanted:?}, heard {got:?}");
    }
}

/// Reads until the only `kind` that `ann` shows stands where `there` says.
async fn until_at(ann: &mut TestClient, kind: &str, there: impl Fn((f64, f64, f64)) -> bool) {
    let wanted = entity_kind(kind);
    let deadline = clock::now() + Duration::from_secs(30);
    while !ann
        .entities()
        .any(|e| e.kind == wanted && there(e.position))
    {
        assert!(clock::now() < deadline, "{kind} does not get there");
        seen(ann, 50).await;
    }
}

async fn gone(ann: &mut TestClient, kind: &str) {
    let wanted = entity_kind(kind);
    let deadline = clock::now() + Duration::from_secs(30);
    while ann.entity_of_kind(wanted).is_some() {
        assert!(clock::now() < deadline, "{kind} stays");
        seen(ann, 100).await;
    }
}

/// Puts down a stand, a cart and a boat.
async fn place(instance: &Instance, ann: &mut TestClient) {
    scene::fill(instance, [-4, 62, -4], [8, 62, 8], "stone");
    put(ann, "armor_stand", [-2, 62, 1], BlockFace::Up, 1).await;
    instance.command("cart");
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (90.0, 45.0), 2)
        .await
        .unwrap();
    for kind in KINDS {
        id_of(ann, kind).await;
    }
}

/// Tags each as a plugin and as `/tag`, and leaves it with `fleet`.
async fn tag(instance: &Instance, ann: &mut TestClient) {
    for kind in KINDS {
        let tags = format!("any tags @e[type={kind}]");
        instance.command(&format!("any tag @e[type={kind}]"));
        told(instance, ann, &tags, &format!("minecraft:{kind} [marked]")).await;
        scene::tag(instance, &format!("@e[type={kind}]"), "fleet");
        told(
            instance,
            ann,
            &tags,
            &format!("minecraft:{kind} [fleet,marked]"),
        )
        .await;
        instance.command(&format!("any untag @e[type={kind}]"));
        told(instance, ann, &tags, &format!("minecraft:{kind} [fleet]")).await;
    }
}

/// Teleports each, and pushes what has a velocity. The stand falls to the floor.
async fn move_all(instance: &Instance, ann: &mut TestClient) {
    instance.command("any teleport @e[type=armor_stand]");
    until_at(ann, "armor_stand", |at| at == (6.5, 63.0, 6.5)).await;
    for kind in ["minecart", "oak_boat"] {
        instance.command(&format!("any teleport @e[type={kind}]"));
        until_at(ann, kind, |(x, _, z)| (x, z) == (6.5, 6.5)).await;
        // Once it lies on the floor, a push takes it up.
        until_at(ann, kind, |(_, y, _)| y < 63.1).await;
        instance.command(&format!("any push @e[type={kind}]"));
        until_at(ann, kind, |(_, y, _)| y > 63.5).await;
    }
}

#[tokio::test]
async fn acts_and_tags_reach_carts_boats_and_stands() {
    let storage = tempfile::tempdir().unwrap();
    let extra = with_mobs(&world("creative", 0.5, Some(&storage.path().join("world"))));
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));

    let instance = start_plugins(&dir, &extra).await;
    let (mut ann, _) = enter(&instance, "Ann").await;
    place(&instance, &mut ann).await;
    tag(&instance, &mut ann).await;
    instance.shutdown().await;

    let instance = start_plugins(&dir, &extra).await;
    let (mut ann, _) = enter(&instance, "Ann").await;
    for kind in KINDS {
        let tags = format!("any tags @e[type={kind},tag=fleet]");
        told(
            &instance,
            &mut ann,
            &tags,
            &format!("minecraft:{kind} [fleet]"),
        )
        .await;
        id_of(&mut ann, kind).await;
    }

    instance.command("any equip @e[type=armor_stand]");
    instance.command("any turn @e[type=armor_stand]");
    let dressed = "armor_stand yaw=90 turn=0 head=diamond_helmet hand=- frame=-";
    reads_stand(&mut ann, dressed).await;
    move_all(&instance, &mut ann).await;

    instance.shutdown().await;

    // Where the stand was put is saved with it, and its tags are.
    let instance = start_plugins(&dir, &extra).await;
    let (mut ann, _) = enter(&instance, "Ann").await;
    for kind in KINDS {
        id_of(&mut ann, kind).await;
    }
    until_at(&mut ann, "armor_stand", |at| at == (6.5, 63.0, 6.5)).await;
    let tags = "any tags @e[type=armor_stand]";
    told(&instance, &mut ann, tags, "minecraft:armor_stand [fleet]").await;

    instance.command("any remove @e[type=armor_stand]");
    gone(&mut ann, "armor_stand").await;
    instance.command("any remove @e[type=minecart]");
    gone(&mut ann, "minecart").await;
    instance.command("any kill @e[type=oak_boat]");
    gone(&mut ann, "oak_boat").await;
    instance.shutdown().await;
}
