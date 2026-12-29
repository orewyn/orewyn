//! A block that a bucket pours over drops as vanilla's does.
//!
//! A dispenser pours into the block in front of it. A player's bucket goes there only past what
//! the block's shape leaves free, and the shapes of plants and torches are whole cubes (the
//! `ponytail:` note of the ray).

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::TestClient;

use super::{dropped, item, seen, with};
use crate::common::building::{joined, start, world};

/// Sets `block` on `ground`, has a dispenser pour `bucket` over it and returns what dropped.
async fn dispense(
    instance: &Instance,
    ann: &mut TestClient,
    [ground, block, bucket]: [&str; 3],
) -> Vec<i32> {
    // All the water of the pour before at once: what is left of it would flow back and wash
    // the block before the bucket does.
    instance.command("fill -6 63 -8 10 63 8 air replace water");
    instance.command("setblock 4 63 0 air");
    instance.command("setblock 3 63 0 air");
    instance.command(&format!("setblock 2 62 0 {ground}"));
    instance.command(&format!("setblock 2 63 0 {block}"));
    instance.command(&format!(
        r#"setblock 3 63 0 dispenser[facing=west]{{Items:[{{Slot:0b,id:"minecraft:{bucket}",count:1}}]}}"#
    ));
    seen(ann, 300).await;
    instance.command("setblock 4 63 0 redstone_block");
    dropped(&ann.seen_in(Duration::from_millis(1_000)).await.unwrap())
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
        assert_eq!(dispense(&instance, &mut ann, case).await, want, "{case:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn grass_drops_seeds_now_and_then_under_water_from_a_bucket() {
    hurry();
    // A fixed seed, so that the same pour gives the seeds on every run.
    let config = world("survival", 0.5, None) + "seed = \"1\"\n";
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    let case = ["grass_block", "short_grass", "water_bucket"];
    let mut got = Vec::new();
    // Grass gives seeds one time in eight.
    for _ in 0..60 {
        got = dispense(&instance, &mut ann, case).await;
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
    instance.command("setblock 2 63 0 flower_pot");
    instance.command("give Ann water_bucket");
    seen(&mut ann, 300).await;
    // At the floor in front of the pot, in its block: the water goes where the pot stands.
    ann.use_item(InteractionHand::MainHand, (-90.0, 43.6), 1)
        .await
        .unwrap();
    let got = ann.seen_in(Duration::from_millis(1_000)).await.unwrap();
    assert_eq!(dropped(&got), [item("flower_pot")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn nothing_drops_under_a_bucket_with_the_rule_off() {
    let (instance, mut ann) = with("survival", None).await;
    instance.command("gamerule block_drops false");
    let case = ["stone", "torch", "water_bucket"];
    assert_eq!(dispense(&instance, &mut ann, case).await, Vec::<i32>::new());
    instance.shutdown().await;
}
