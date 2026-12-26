//! A client in a generated mineshaft finds a chest minecart, and it holds loot.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use orewyn::storage::anvil::block_entity_nbt;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::vanilla::worldgen::provider::VanillaOverworld;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    CartKind, Chunk, ChunkPos, Dimension, Formats, Preset, Status, Strategy,
};

use crate::common::building::{plain, registry_id};
use crate::common::inventory::Player;

/// The seed and the start chunk of one of its mineshafts, as the reference recording has it.
const SEED: i64 = 12_345;
const START: (i32, i32) = (-4, 1);

/// Where the generator puts the first chest minecart around the start.
fn first_cart() -> [f64; 3] {
    let blocks = Arc::new(crate::common::flat::registry());
    let biomes = crate::common::vanilla::biomes();
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    let world = WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: SEED,
        structures: true,
        dimension: "minecraft:overworld".to_owned(),
        preset: Preset::Normal,
    };
    let generator = VanillaOverworld::new(crate::common::vanilla::dir(), blocks, biomes)
        .saving_block_entities(block_entity_nbt);
    let near = |d: i32| (-d..=d).flat_map(move |x| (-d..=d).map(move |z| (x, z)));
    near(4)
        .find_map(|(dx, dz)| {
            let pos = ChunkPos {
                x: START.0 + dx,
                z: START.1 + dz,
            };
            let empty = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
            let chunk = generator
                .generate(&world, empty, Status::Features, &[])
                .unwrap();
            let carts = chunk.minecarts?;
            let cart = carts.into_iter().find(|c| c.kind == CartKind::Chest)?;
            Some(cart.position)
        })
        .expect("a chest minecart near the mineshaft")
}

#[tokio::test]
async fn a_chest_cart_of_a_mineshaft_holds_its_loot() {
    let [x, y, z] = first_cart();
    let text = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"{SEED}\"\n\
         game-mode = \"creative\"\ngenerator = \"vanilla:overworld\"\nspawn = [{x}, {y}, {z}]\n"
    );
    let instance = orewyn::instance::Instance::start(&plain(&text))
        .await
        .unwrap();
    // The entities arrive with their chunks, so nothing may wait for the chunks and skip them.
    let (mut client, _) = crate::common::worlds::join(&instance, "Ann").await;
    let chest_cart = registry_id("entity_type", "chest_minecart");
    let deadline = Instant::now() + Duration::from_mins(3);
    let id = 'found: loop {
        assert!(
            Instant::now() < deadline,
            "no chest minecart at {x} {y} {z}"
        );
        for seen in client.others_for(Duration::from_secs(1)).await.unwrap() {
            if let Other::Spawned {
                id, kind, position, ..
            } = seen
                && kind == chest_cart
                && (position.0 - x).hypot(position.2 - z) < 1.0
            {
                break 'found id;
            }
        }
    };

    let mut ann = Player::new(client);
    ann.client
        .use_entity(id, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    let filled = (0..27).filter(|&slot| ann.screen().at(slot).is_some());
    assert!(filled.count() > 0, "{:?}", ann.screen());
    instance.shutdown().await;
}
