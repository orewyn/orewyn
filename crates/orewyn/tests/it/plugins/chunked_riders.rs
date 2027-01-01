//! Selectors find minecarts, boats and placed entities, and a plugin seats each on another
//! through `host:entities/any` (ADR-2734).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};

use crate::common::building::{HOTBAR, item, start_plugins};
use crate::common::plugins;
use crate::common::worlds::{entity_kind, seen};
use crate::mobs_hurt::config;
use crate::placed_entities::put;
use crate::plugins::any_mount::{carries, creative, enter, reads, summon};

/// The entity ID of the only `kind` that `client` shows, once it shows one.
pub(crate) async fn id_of(client: &mut TestClient, kind: &str) -> i32 {
    let wanted = entity_kind(kind);
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        if let Some(id) = client.entity_of_kind(wanted) {
            return id;
        }
        assert!(clock::now() < deadline, "no {kind} is shown");
        seen(client, 100).await;
    }
}

/// Reads until `client` shows a `kind` at `to`.
async fn moved(client: &mut TestClient, kind: &str, to: (f64, f64, f64)) {
    let wanted = entity_kind(kind);
    let deadline = clock::now() + Duration::from_secs(30);
    while !client
        .entities()
        .any(|e| e.kind == wanted && e.position == to)
    {
        assert!(clock::now() < deadline, "no {kind} is at {to:?}");
        seen(client, 100).await;
    }
}

#[tokio::test]
async fn carts_boats_and_stands_ride_and_carry_as_entities_do() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let (mut ann, ann_own) = enter(&instance, "Ann").await;
    let horse = summon(&instance, &mut ann, "horse", 6.5).await;
    scene::gamemode(&instance, "Ann", "creative");
    scene::fill(&instance, [-4, 62, -4], [8, 62, 4], "stone");
    creative(&mut ann).await;
    put(&mut ann, "armor_stand", [-2, 62, 1], BlockFace::Up, 1).await;
    let stand = id_of(&mut ann, "armor_stand").await;
    instance.command("cart");
    let cart = id_of(&mut ann, "minecart").await;
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (90.0, 45.0), 2)
        .await
        .unwrap();
    let boat = id_of(&mut ann, "oak_boat").await;

    let found = [
        "armor_stand in orewyn:world on - with []",
        "minecart in orewyn:world on - with []",
        "oak_boat in orewyn:world on - with []",
    ];
    reads(&instance, &mut ann, "riding @e", &found).await;
    let one = ["minecart in orewyn:world on - with []"];
    reads(&instance, &mut ann, "riding @e[type=minecart]", &one).await;

    // Each rides a mob.
    for (kind, id) in [
        ("minecart", cart),
        ("oak_boat", boat),
        ("armor_stand", stand),
    ] {
        let seat = format!("seat @e[type={kind}] @e[type=horse]");
        carries(&instance, &mut ann, &seat, horse, &[id]).await;
        let rides = format!("{kind} in orewyn:world on horse with []");
        let both = [rides, format!("horse in orewyn:world on - with [{kind}]")];
        let both: Vec<&str> = both.iter().map(String::as_str).collect();
        reads(&instance, &mut ann, "riding @e", &both).await;
        let off = format!("any dismount @e[type={kind}]");
        carries(&instance, &mut ann, &off, horse, &[]).await;
    }

    // A stand is a vehicle too, and rides a cart while it carries.
    let on_stand = "seat Ann @e[type=armor_stand]";
    carries(&instance, &mut ann, on_stand, stand, &[ann_own]).await;
    let on_cart = "seat @e[type=armor_stand] @e[type=minecart]";
    carries(&instance, &mut ann, on_cart, cart, &[stand]).await;
    let stacked = [
        "Ann in orewyn:world on armor_stand with []",
        "armor_stand in orewyn:world on minecart with [Ann]",
        "minecart in orewyn:world on - with [armor_stand]",
    ];
    reads(&instance, &mut ann, "riding @e", &stacked).await;

    // A teleport takes a cart and its riders along.
    instance.command("any dismount @e[type=armor_stand]");
    instance.command("any dismount Ann");
    scene::teleport(&instance, "@e[type=minecart]", [5.5, 63.0, -2.5]);
    moved(&mut ann, "minecart", (5.5, 63.0, -2.5)).await;

    // The saved name and tags of a placed stand, which a command can not change.
    ann.command("stand mark").await.unwrap();
    let named = ["armor_stand in orewyn:world on - with []"];
    reads(
        &instance,
        &mut ann,
        "riding @e[tag=marked,name=Post]",
        &named,
    )
    .await;
    instance.shutdown().await;
}
