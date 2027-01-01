//! A mob that lightning turns into another stays where it rides, and keeps its riders
//! (issue #1189).

use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};
use serde_json::json;
use uuid::Uuid;

use super::struck::{bolt, stage};
use crate::common::building::{HOTBAR, item, joined, registry_id};
use crate::common::mobs::riders;
use crate::common::scene;
use crate::common::worlds::others_until;

/// Summons a mob at the strike and returns how clients name it.
async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str) -> (i32, Uuid) {
    scene::summon(instance, kind, [0.5, 63.0, 0.5], "");
    let got = others_until(ann, |got| find(got, kind).is_some()).await;
    spawned(&got, kind)
}

fn find(got: &[Other], wanted: &str) -> Option<(i32, Uuid)> {
    let wanted = registry_id("entity_type", wanted);
    got.iter().find_map(|o| match o {
        Other::Spawned { id, uuid, kind, .. } if *kind == wanted => Some((*id, *uuid)),
        _ => None,
    })
}

fn spawned(got: &[Other], wanted: &str) -> (i32, Uuid) {
    find(got, wanted).unwrap_or_else(|| panic!("no such spawn: {got:?}"))
}

#[tokio::test]
async fn a_sheared_mooshroom_leaves_a_cow_in_its_boat() {
    let (instance, mut ann) = stage(&json!({"difficulty": "normal", "fire": false})).await;
    // Ann places a boat from beside the spot, looking down to the east.
    ann.move_to(-1.5, 63.0, 0.5).await.unwrap();
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 45.0), 1)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| find(got, "oak_boat").is_some()).await;
    let (boat, _) = spawned(&got, "oak_boat");
    scene::summon(&instance, "mooshroom", [0.5, 63.0, 0.5], "");
    let got = others_until(&mut ann, |got| {
        find(got, "mooshroom").is_some_and(|(m, _)| riders(got, boat) == Some(&[m][..]))
    })
    .await;
    let (mooshroom, _) = spawned(&got, "mooshroom");
    assert_eq!(riders(&got, boat), Some(&[mooshroom][..]), "{got:?}");

    // Ann takes the helm: a steered boat takes no mob in, so the cow cannot board anew.
    let mut bob = joined(&instance, "Bob").await;
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = others_until(&mut bob, |got| {
        riders(got, boat).is_some_and(|r| r.len() == 2)
    })
    .await;
    let helm = riders(&got, boat).unwrap()[0];
    assert_eq!(riders(&got, boat), Some(&[helm, mooshroom][..]), "{got:?}");

    bob.move_to(1.5, 63.0, 0.5).await.unwrap();
    bob.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    bob.use_entity(mooshroom, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = others_until(&mut bob, |got| {
        find(got, "cow").is_some_and(|(cow, _)| riders(got, boat) == Some(&[helm, cow][..]))
    })
    .await;
    let (cow, _) = spawned(&got, "cow");
    assert_eq!(riders(&got, boat), Some(&[helm, cow][..]), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_converted_mob_keeps_the_entity_it_rides_and_its_riders() {
    let (instance, mut ann) = stage(&json!({"difficulty": "normal", "fire": false})).await;
    let (below, carrier) = summon(&instance, &mut ann, "armor_stand").await;
    let (under, pig) = summon(&instance, &mut ann, "pig").await;
    let (skeleton, rider) = summon(&instance, &mut ann, "skeleton").await;
    for (rider, vehicle) in [(pig, carrier), (rider, pig)] {
        instance.entity(EntityOp::Ride {
            rider,
            vehicle: Some(vehicle),
        });
    }
    others_until(&mut ann, |got| {
        riders(got, below) == Some(&[under][..]) && riders(got, under) == Some(&[skeleton][..])
    })
    .await;

    bolt(&instance);
    let got = others_until(&mut ann, |got| {
        find(got, "zombified_piglin").is_some_and(|(piglin, _)| {
            riders(got, below) == Some(&[piglin][..])
                && riders(got, piglin) == Some(&[skeleton][..])
        })
    })
    .await;
    let (piglin, _) = spawned(&got, "zombified_piglin");
    assert_eq!(riders(&got, below), Some(&[piglin][..]), "{got:?}");
    assert_eq!(riders(&got, piglin), Some(&[skeleton][..]), "{got:?}");
    instance.shutdown().await;
}
