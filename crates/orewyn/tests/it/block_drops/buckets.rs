//! A block that a bucket pours over drops as vanilla's does.
//!
//! A dispenser pours into the block in front of it. A player's bucket goes there only past what
//! the block's shape leaves free, and the shapes of plants and torches are whole cubes (the
//! `ponytail:` note of the ray).

use crate::common::clock::hurry;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Seen, TestClient};

use super::{dropped, drops, item, with};
use crate::common::building::{inventory, joined, passes, state_of, world};
use crate::common::scene;
use crate::common::worlds::seen_until;

/// Sets `block` on `ground`, has a dispenser pour `bucket` over it and returns what the client
/// saw, up to a block that is set after the pour: what dropped is in it.
async fn dispense(
    instance: &Instance,
    ann: &mut TestClient,
    [ground, block, bucket]: [&str; 3],
) -> Vec<Seen> {
    // All the water of the pour before at once: what is left of it would flow back and wash
    // the block before the bucket does.
    scene::fill(instance, [-6, 63, -8], [10, 63, 8], "air replace water");
    scene::block(instance, [4, 63, 0], "air");
    scene::block(instance, [3, 63, 0], "air");
    scene::block(instance, [4, 64, 0], "air");
    scene::block(instance, [2, 62, 0], ground);
    scene::block(instance, [2, 63, 0], block);
    let items = format!(r#"{{Items:[{{Slot:0b,id:"minecraft:{bucket}",count:1}}]}}"#);
    scene::block(
        instance,
        [3, 63, 0],
        &format!("dispenser[facing=west]{items}"),
    );
    passes(ann, [2, 63, 0], block).await;
    scene::block(instance, [4, 63, 0], "redstone_block");
    let fluid = state_of(bucket.trim_end_matches("_bucket"));
    let mut got = seen_until(ann, |c, _| c.block_at(2, 63, 0) == fluid).await;
    scene::block(instance, [4, 64, 0], "glass");
    let glass = state_of("glass");
    got.extend(seen_until(ann, |c, _| c.block_at(4, 64, 0) == glass).await);
    got
}

#[tokio::test]
async fn a_torch_and_a_crop_drop_under_water_from_a_bucket_but_not_under_lava() {
    for (case, want) in [
        (["stone", "torch", "water_bucket"], vec![item("torch")]),
        (
            ["farmland", "wheat", "water_bucket"],
            vec![item("wheat_seeds")],
        ),
        (["stone", "torch", "lava_bucket"], Vec::new()),
    ] {
        let (instance, mut ann) = with("survival", None).await;
        let got = dispense(&instance, &mut ann, case).await;
        assert_eq!(drops(&mut ann, got, want.len()).await, want, "{case:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn grass_drops_seeds_now_and_then_under_water_from_a_bucket() {
    hurry();
    // A fixed seed, so that the same pour gives the seeds on every run.
    let config = world("survival", 0.5, None) + "seed = \"1\"\n";
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    let case = ["grass_block", "short_grass", "water_bucket"];
    let mut got = Vec::new();
    // Grass gives seeds one time in eight.
    for _ in 0..60 {
        got = dropped(&dispense(&instance, &mut ann, case).await);
        if !got.is_empty() {
            break;
        }
    }
    assert_eq!(got, [item("wheat_seeds")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_flower_pot_drops_under_a_players_bucket() {
    let (instance, mut ann) = with("survival", None).await;
    scene::block(&instance, [2, 63, 0], "flower_pot");
    scene::give(&instance, "Ann", "water_bucket", 1);
    let pot = state_of("flower_pot");
    seen_until(&mut ann, |c, got| {
        let holds = inventory(got).is_some_and(|s| s.at(36).is_some());
        holds && c.block_at(2, 63, 0) == pot
    })
    .await;
    // At the floor in front of the pot, in its block: the water goes where the pot stands.
    ann.use_item(InteractionHand::MainHand, (-90.0, 43.6), 1)
        .await
        .unwrap();
    let water = state_of("water");
    let got = seen_until(&mut ann, |c, _| c.block_at(2, 63, 0) == water).await;
    assert_eq!(drops(&mut ann, got, 1).await, [item("flower_pot")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn nothing_drops_under_a_bucket_with_the_rule_off() {
    let (instance, mut ann) = with("survival", None).await;
    scene::gamerule(&instance, "block_drops", false);
    let case = ["stone", "torch", "water_bucket"];
    let got = dispense(&instance, &mut ann, case).await;
    assert_eq!(drops(&mut ann, got, 0).await, Vec::<i32>::new());
    instance.shutdown().await;
}
