//! A mob that lightning turns into another stays where it rides, and keeps its riders
//! (issue #1189).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};
use serde_json::json;
use uuid::Uuid;

use super::struck::{bolt, stage};
use crate::common::building::{HOTBAR, item, joined, registry_id};

async fn seen(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// Summons a mob at the strike and returns how clients name it.
async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str) -> (i32, Uuid) {
    instance.command(&format!("summon {kind} 0.5 63 0.5"));
    spawned(&seen(ann, 600).await, kind)
}

fn spawned(got: &[Other], wanted: &str) -> (i32, Uuid) {
    let wanted = registry_id("entity_type", wanted);
    got.iter()
        .find_map(|o| match o {
            Other::Spawned { id, uuid, kind, .. } if *kind == wanted => Some((*id, *uuid)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no such spawn: {got:?}"))
}

/// The riders of `vehicle` that the client heard of last.
fn riders(got: &[Other], vehicle: i32) -> Option<&[i32]> {
    got.iter().rev().find_map(|o| match o {
        Other::Passengers { vehicle: v, riders } if *v == vehicle => Some(riders.as_slice()),
        _ => None,
    })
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
    let (boat, _) = spawned(&seen(&mut ann, 600).await, "oak_boat");
    instance.command("summon mooshroom 0.5 63 0.5");
    let got = seen(&mut ann, 800).await;
    let (mooshroom, _) = spawned(&got, "mooshroom");
    assert_eq!(riders(&got, boat), Some(&[mooshroom][..]), "{got:?}");

    // Ann takes the helm: a steered boat takes no mob in, so the cow cannot board anew.
    let mut bob = joined(&instance, "Bob").await;
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = seen(&mut bob, 800).await;
    let helm = riders(&got, boat).unwrap()[0];
    assert_eq!(riders(&got, boat), Some(&[helm, mooshroom][..]), "{got:?}");

    bob.move_to(1.5, 63.0, 0.5).await.unwrap();
    bob.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    bob.use_entity(mooshroom, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = seen(&mut bob, 800).await;
    let (cow, _) = spawned(&got, "cow");
    assert_eq!(riders(&got, boat), Some(&[helm, cow][..]), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_converted_mob_keeps_the_entity_it_rides_and_its_riders() {
    let (instance, mut ann) = stage(&json!({"difficulty": "normal", "fire": false})).await;
    let (below, carrier) = summon(&instance, &mut ann, "armor_stand").await;
    let (_, pig) = summon(&instance, &mut ann, "pig").await;
    instance.command("summon skeleton 0.5 63 0.5");
    let (skeleton, rider) = spawned(&seen(&mut ann, 600).await, "skeleton");
    for (rider, vehicle) in [(pig, carrier), (rider, pig)] {
        instance.entity(EntityOp::Ride {
            rider,
            vehicle: Some(vehicle),
        });
    }
    seen(&mut ann, 500).await;

    bolt(&instance);
    let got = seen(&mut ann, 1_500).await;
    let (piglin, _) = spawned(&got, "zombified_piglin");
    assert_eq!(riders(&got, below), Some(&[piglin][..]), "{got:?}");
    assert_eq!(riders(&got, piglin), Some(&[skeleton][..]), "{got:?}");
    instance.shutdown().await;
}
