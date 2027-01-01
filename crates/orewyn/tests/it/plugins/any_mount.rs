//! A plugin seats players and entities on each other through `host:entities/any`, and clients
//! see the riders (ADR-0768).

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{HOTBAR, item, start_plugins};
use crate::common::plugins;
use crate::common::worlds::{join, seen_until};
use crate::mobs_hurt::{config, next, spawned};

/// Reads until `who` hears that `vehicle` carries exactly `riders`. A failure names `step`
/// and every rider list that was heard instead.
pub(crate) async fn hears(who: &mut TestClient, step: &str, vehicle: i32, riders: &[i32]) {
    let expected = Other::Passengers {
        vehicle,
        riders: riders.to_vec(),
    };
    let deadline = clock::now() + Duration::from_secs(30);
    let mut heard = Vec::new();
    while !heard.contains(&expected) {
        assert!(
            clock::now() < deadline,
            "{step}: wanted {expected:?}, heard {heard:?}"
        );
        let seen = who.others_in(Duration::from_millis(100)).await.unwrap();
        heard.extend(
            seen.into_iter()
                .filter(|o| matches!(o, Other::Passengers { .. })),
        );
    }
}

/// Runs `line` and reads until `who` hears that `vehicle` carries exactly `riders`.
pub(crate) async fn carries(
    instance: &Instance,
    who: &mut TestClient,
    line: &str,
    vehicle: i32,
    riders: &[i32],
) {
    instance.command(line);
    hears(who, line, vehicle, riders).await;
}

/// Asks `line` until the answer that `who` hears has every part of `parts`: a read sees the
/// last tick, and the command that seats may still be queued.
pub(crate) async fn reads(instance: &Instance, who: &mut TestClient, line: &str, parts: &[&str]) {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut last = String::new();
    loop {
        instance.command(line);
        let seen = who.seen_for(Duration::from_millis(200)).await.unwrap();
        for seen in seen {
            if let Seen::Message(m) = seen
                && m.starts_with("riding: ")
            {
                last = m;
            }
        }
        if parts.iter().all(|part| last.contains(&format!("{part};"))) {
            return;
        }
        assert!(
            clock::now() < deadline,
            "{line}: wanted {parts:?}, heard {last:?}"
        );
    }
}

/// A joined client and its own entity ID.
pub(crate) async fn enter(instance: &Instance, name: &str) -> (TestClient, i32) {
    let (mut client, info) = join(instance, name).await;
    let wait = Duration::from_secs(30);
    assert!(client.wait_for_chunks(25, wait).await.unwrap());
    (client, info.entity_id)
}

/// Reads until `ann` is in creative mode: a scene takes effect after its tick.
pub(crate) async fn creative(ann: &mut TestClient) {
    let creative = |s: &Seen| *s == Seen::GameMode(1);
    seen_until(ann, |_, got| got.iter().any(creative)).await;
}

pub(crate) async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str, x: f64) -> i32 {
    scene::summon(instance, kind, [x, 63.0, 0.5], "");
    let seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    spawned(&seen, kind)[0]
}

#[tokio::test]
async fn clients_see_what_a_plugin_seats_on_a_mob_and_on_a_player() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let (mut ann, ann_own) = enter(&instance, "Ann").await;
    let cow = summon(&instance, &mut ann, "cow", 3.5).await;
    let pig = summon(&instance, &mut ann, "pig", 2.5).await;
    let stand = summon(&instance, &mut ann, "armor_stand", -2.5).await;
    // Bob is not made to wait for chunks, which would drop the spawns that the test reads.
    let (mut bob, joined) = join(&instance, "Bob").await;
    let own = joined.entity_id;
    let bob_at_ann = next(&mut ann, |s| !spawned(s, "player").is_empty()).await;
    let bob_id = spawned(&bob_at_ann, "player")[0];
    let at_bob = next(&mut bob, |s| {
        !spawned(s, "pig").is_empty() && !spawned(s, "player").is_empty()
    })
    .await;
    let (pig_at_bob, ann_at_bob) = (spawned(&at_bob, "pig")[0], spawned(&at_bob, "player")[0]);

    // A mob on a mob, then a player on a mob without a body of its own.
    let on_cow = "seat @e[type=pig] @e[type=cow]";
    carries(&instance, &mut ann, on_cow, cow, &[pig]).await;
    carries(&instance, &mut ann, "any dismount @e[type=pig]", cow, &[]).await;
    let on_stand = "seat Bob @e[type=armor_stand]";
    carries(&instance, &mut ann, on_stand, stand, &[bob_id]).await;
    carries(&instance, &mut ann, "any dismount Bob", stand, &[]).await;

    // A mob on a player: the player's own client hears it too.
    carries(&instance, &mut ann, "seat @e[type=pig] Bob", bob_id, &[pig]).await;
    hears(&mut bob, "Bob hears of the pig", own, &[pig_at_bob]).await;

    // A player on that player, beside the mob. Bob can not then ride what rides Bob.
    instance.command("seat Ann Bob");
    let both = [pig_at_bob, ann_at_bob];
    hears(&mut bob, "Bob hears of Ann", own, &both).await;
    instance.command("seat Bob Ann");
    carries(
        &instance,
        &mut ann,
        "any dismount @e[type=pig]",
        bob_id,
        &[ann_own],
    )
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_who_rides_what_and_in_which_world() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let (mut ann, _) = enter(&instance, "Ann").await;
    summon(&instance, &mut ann, "cow", 3.5).await;
    summon(&instance, &mut ann, "pig", 2.5).await;
    let all = "riding @e";
    let alone = [
        "Ann in orewyn:world on - with []",
        "cow in orewyn:world on - with []",
        "pig in orewyn:world on - with []",
    ];
    reads(&instance, &mut ann, all, &alone).await;

    // A pig on a cow, and Ann on the pig.
    instance.command("seat @e[type=pig] @e[type=cow]");
    instance.command("seat Ann @e[type=pig]");
    let stacked = [
        "Ann in orewyn:world on pig with []",
        "pig in orewyn:world on cow with [Ann]",
        "cow in orewyn:world on - with [pig]",
    ];
    reads(&instance, &mut ann, all, &stacked).await;

    instance.command("any dismount Ann");
    instance.command("any dismount @e[type=pig]");
    reads(&instance, &mut ann, all, &alone).await;

    // A minecart is in no selector, and is read by the UUID it is placed by.
    instance.command("any dismount Ann");
    instance.command("cart");
    next(&mut ann, |s| !spawned(s, "minecart").is_empty()).await;
    instance.command("board Ann minecart");
    let carted = ["Ann in orewyn:world on minecart with []"];
    reads(&instance, &mut ann, "riding Ann", &carted).await;
    instance.shutdown().await;
}

/// No mob is in this world: one that fits gets into a boat by itself and takes a seat.
#[tokio::test]
async fn a_plugin_reads_a_rider_of_what_no_selector_names() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let (mut ann, _) = enter(&instance, "Ann").await;

    // A boat is in no selector, so it is read by the kind it was placed as. Ann places one
    // and gets in by hand.
    scene::gamemode(&instance, "Ann", "creative");
    scene::fill(&instance, [0, 63, -4], [8, 63, 4], "stone");
    creative(&mut ann).await;
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 45.0), 1)
        .await
        .unwrap();
    let seen = next(&mut ann, |s| !spawned(s, "oak_boat").is_empty()).await;
    let boat = spawned(&seen, "oak_boat")[0];
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    let boated = ["Ann in orewyn:world on oak_boat with []"];
    reads(&instance, &mut ann, "riding Ann", &boated).await;
    instance.shutdown().await;
}
