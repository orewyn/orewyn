//! The container of a block hook is also that of a minecart or chest boat that reaches into
//! the block: the claimed hoppers of `test:movers` fill one and empty it again
//! ([ADR-4070](../../../../../docs/adr/ADR-4070-a-hook-reaches-minecart-containers.md)).

use orewyn::instance::{Instance, WorldProviders};

use crate::common;
use common::building::{HOTBAR, item, joined, world};
use common::clock::hurry;
use common::flat::flat;
use common::inventory::Player;
use common::plugins::{config, stage};
use common::scene;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

const MOVERS: &str = "id = \"test:movers\"\nversion = \"1.0.0\"\n\
     [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:inventory/read\",\n\
     \"host:inventory/write\", \"host:recipes/read\", \"host:log/write\", \"host:entities/write\",\n\
     \"host:players/read\", \"host:progress/write\"]\n\
     [blocks]\n\"minecraft:hopper\" = [\"block-entity-tick\"]\n";

/// The item and count of the first slot of the screen.
fn slot(ann: &Player) -> Option<(i32, i32)> {
    ann.screen().at(0).map(|s| (s.item, s.count))
}

/// Has `ann` set `vehicle` on top of the hopper in the column `x`: a cart on a rail, and a
/// boat where they look.
async fn put(ann: &mut Player, x: i32, vehicle: &str) {
    ann.client
        .set_creative_slot(HOTBAR, item(vehicle))
        .await
        .unwrap();
    if vehicle == "chest_minecart" {
        ann.use_on([x, 64, 0]).await;
    } else {
        ann.client
            .use_item(InteractionHand::MainHand, (0.0, 21.5), 1000)
            .await
            .unwrap();
    }
    ann.wait(500).await;
}

#[tokio::test]
async fn a_claimed_hopper_fills_and_empties_a_minecart_and_a_chest_boat() {
    hurry();
    let dir = scene::add(stage(&[("orewyn_test_movers", &[MOVERS.to_owned()])]));
    let physics = "physics = \"vanilla:physics\"\n";
    let config = config(&dir, &(world("creative", 0.5, None) + physics));
    let providers = WorldProviders::default().generator("test:flat", flat());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts");
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // Each column, from the top: a chest, a hopper, the vehicle, a hopper, a chest. The only
    // way down is through the vehicle.
    for (x, vehicle) in [(-2, "chest_minecart"), (-5, "oak_chest_boat")] {
        scene::block(&instance, [x, 62, 0], "chest");
        scene::block(&instance, [x, 63, 0], "hopper{Items:[]}");
        scene::teleport(&instance, "Ann", [f64::from(x) + 0.5, 63.0, -1.5]);
        ann.wait(500).await;
        if vehicle == "chest_minecart" {
            scene::block(&instance, [x, 64, 0], "rail");
        }
        put(&mut ann, x, vehicle).await;
        scene::block(&instance, [x, 65, 0], "hopper{Items:[]}");
        let chest = "chest{Items:[{Slot:0b,id:\"minecraft:cobblestone\",count:2}]}";
        scene::block(&instance, [x, 66, 0], chest);
        let cobblestone = Some((item("cobblestone"), 2));
        let mut held = None;
        for _ in 0..20 {
            ann.use_on([x, 62, 0]).await;
            held = slot(&ann);
            ann.close().await;
            if held == cobblestone {
                break;
            }
        }
        assert_eq!(held, cobblestone, "through the {vehicle}");
    }
    instance.shutdown().await;
}
