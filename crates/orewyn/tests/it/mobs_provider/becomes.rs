//! A plugin that provides the mobs of a world (`test:herd`) turns a mob into one of another
//! type: a zombie into a drowned, on foot and between what it rides and what rides it.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};
use uuid::Uuid;

use crate::common::mobs::{herd_world, removed, riders};
use crate::common::worlds::{entity_kind, others_until};

/// The metadata indices of a custom name and of the baby flag.
const NAME: u8 = 2;
const BABY: u8 = 16;
/// The equipment slot of the head.
const HEAD: u8 = 5;

/// How clients name the first mob of `kind` that appeared.
fn spawned(got: &[Other], kind: &str) -> Option<(i32, Uuid)> {
    let wanted = entity_kind(kind);
    got.iter().find_map(|o| match o {
        Other::Spawned { id, uuid, kind, .. } if *kind == wanted => Some((*id, *uuid)),
        _ => None,
    })
}

async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str, data: &str) -> (i32, Uuid) {
    scene::summon(instance, kind, [2.5, 63.0, 0.5], data);
    let got = others_until(ann, |got| spawned(got, kind).is_some()).await;
    spawned(&got, kind).unwrap()
}

fn has(got: &[Other], of: i32, wanted: impl Fn(u8, &EntityDataValue) -> bool) -> bool {
    got.iter().any(|o| match o {
        Other::Described { id, values } if *id == of => {
            values.iter().any(|(index, value)| wanted(*index, value))
        }
        _ => false,
    })
}

fn named(got: &[Other], of: i32) -> bool {
    has(got, of, |index, value| {
        index == NAME && matches!(value, EntityDataValue::OptionalComponent { value: Some(_) })
    })
}

fn is_baby(got: &[Other], of: i32) -> bool {
    has(got, of, |index, value| {
        index == BABY && matches!(value, EntityDataValue::Boolean { value: true })
    })
}

fn helmeted(got: &[Other], of: i32) -> bool {
    got.iter().any(|o| {
        matches!(o, Other::Equipped { id, slots } if *id == of
            && slots.iter().any(|(slot, item)| *slot == HEAD && item.is_some()))
    })
}

#[tokio::test]
async fn a_client_sees_a_mob_become_another_type_in_place() {
    let (instance, mut ann) = herd_world().await;
    let (zombie, _) = summon(&instance, &mut ann, "zombie", "{CustomName:\"Bob\"}").await;
    scene::give(&instance, "Ann", "kelp", 1);
    let got = others_until(&mut ann, |got| {
        spawned(got, "drowned").is_some_and(|(d, _)| removed(got, zombie) && named(got, d))
    })
    .await;
    let (drowned, _) = spawned(&got, "drowned").unwrap();
    assert!(removed(&got, zombie), "{got:?}");
    assert!(named(&got, drowned), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn it_keeps_its_name_gear_age_vehicle_and_riders() {
    let (instance, mut ann) = herd_world().await;
    let (horse, carrier) = summon(&instance, &mut ann, "horse", "{}").await;
    let data = "{CustomName:\"Bob\",IsBaby:1b,\
                equipment:{head:{id:\"minecraft:golden_helmet\",count:1}}}";
    let (walker, zombie) = summon(&instance, &mut ann, "zombie", data).await;
    let (chicken, rider) = summon(&instance, &mut ann, "chicken", "{}").await;
    for (rider, vehicle) in [(zombie, carrier), (rider, zombie)] {
        instance.entity(EntityOp::Ride {
            rider,
            vehicle: Some(vehicle),
        });
    }
    others_until(&mut ann, |got| {
        riders(got, horse).is_some_and(|r| r == [walker])
            && riders(got, walker).is_some_and(|r| r == [chicken])
    })
    .await;

    scene::give(&instance, "Ann", "kelp", 1);
    let got = others_until(&mut ann, |got| {
        spawned(got, "drowned").is_some_and(|(d, _)| {
            riders(got, horse) == Some(&[d][..])
                && riders(got, d) == Some(&[chicken][..])
                && named(got, d)
                && is_baby(got, d)
                && helmeted(got, d)
        })
    })
    .await;
    let (drowned, _) = spawned(&got, "drowned").unwrap();
    assert_eq!(riders(&got, horse), Some(&[drowned][..]), "{got:?}");
    assert_eq!(riders(&got, drowned), Some(&[chicken][..]), "{got:?}");
    assert!(named(&got, drowned), "{got:?}");
    assert!(is_baby(&got, drowned), "{got:?}");
    assert!(helmeted(&got, drowned), "{got:?}");
    instance.shutdown().await;
}
