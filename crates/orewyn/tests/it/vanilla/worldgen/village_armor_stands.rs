//! A client in a generated taiga village armoury finds its armour stands, with their armour,
//! where the vanilla server puts them.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, Vec3f};
use orewyn::tools::testclient::{Other, ShownEntity};

use crate::common::building::{plain, registry_id};
use crate::common::worlds::{entity_kind, join};

/// The pose of the head, in the entity data of an armour stand.
const HEAD: u8 = 16;

/// Seed 8 has a `taiga_armorer_2` here. The positions, rotations and head poses are what
/// `data get entity` of the vanilla server prints for its two stands.
const STANDS: [Stand; 2] = [
    Stand {
        position: (26.5, 68.0, -273.5),
        yaw: 45.0,
        head: [3.978_817, 1.545_424_5, 0.0],
        // The head, slot 5.
        worn: (5, "iron_helmet"),
    },
    Stand {
        position: (28.5, 68.0, -269.5),
        yaw: 90.0,
        head: [2.951_194, -8.386_092, 0.0],
        // The chest, slot 4.
        worn: (4, "iron_chestplate"),
    },
];

struct Stand {
    position: (f64, f64, f64),
    yaw: f32,
    head: [f32; 3],
    worn: (u8, &'static str),
}

#[tokio::test]
async fn a_taiga_armoury_holds_its_armour_stands() {
    let text = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"8\"\n\
                game-mode = \"creative\"\ngenerator = \"vanilla:overworld\"\n\
                spawn = [27.5, 72, -271.5]\n";
    let instance = Instance::start(&plain(text)).await.unwrap();
    let (mut client, _) = join(&instance, "Ann").await;
    let stand = entity_kind("armor_stand");
    // The entities arrive with their chunks, so nothing may wait for the chunks and skip them.
    let (mut ids, mut worn) = (Vec::new(), Vec::new());
    let deadline = Instant::now() + Duration::from_mins(3);
    while ids.len() < STANDS.len() || worn.len() < STANDS.len() {
        assert!(
            Instant::now() < deadline,
            "no two armour stands: {ids:?} {worn:?}"
        );
        for seen in client.others_for(Duration::from_secs(1)).await.unwrap() {
            match seen {
                Other::Spawned { id, uuid, kind, .. } if kind == stand => ids.push((id, uuid)),
                Other::Equipped { id, slots } => worn.push((id, slots)),
                _ => {}
            }
        }
    }
    let stands: Vec<ShownEntity> = client
        .entities()
        .filter(|e| e.kind == stand)
        .cloned()
        .collect();
    assert_eq!(stands.len(), STANDS.len(), "{stands:#?}");
    for expected in STANDS {
        let found = stands.iter().find(|s| s.position == expected.position);
        let found = found.unwrap();
        assert!((found.yaw - expected.yaw).abs() < 1.5, "{found:?}");
        let [x, y, z] = expected.head;
        let pose = EntityDataValue::Rotations {
            value: Vec3f { x, y, z },
        };
        assert_eq!(found.metadata.get(&HEAD), Some(&pose), "{found:?}");
        let id = ids.iter().find(|(_, uuid)| *uuid == found.uuid).unwrap().0;
        let (slot, name) = expected.worn;
        let item = Some(registry_id("item", name));
        let held: Vec<_> = worn.iter().filter(|w| w.0 == id).collect();
        assert!(held.iter().any(|w| w.1.contains(&(slot, item))), "{held:?}");
    }
    instance.shutdown().await;
}
