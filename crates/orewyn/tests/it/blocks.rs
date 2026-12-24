//! Players break and place blocks in creative and survival mode: the other players see it, a
//! plugin can cancel it, and it survives a restart (milestone 0.2.1).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{
    acked, assert_blocks, dig, joined, place, providers, start, state, state_of, world,
};
use common::clients::only;
use common::plugins;
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

#[tokio::test]
async fn creative_building_is_seen_by_others_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 62, 0], 1).await;
    place(&mut ann, "stone", [3, 62, 0], 2).await;
    place(&mut ann, "oak_door", [0, 62, 3], 3).await;
    place(&mut ann, "stone", [-3, 62, 0], 4).await;
    place(&mut ann, "torch", [-3, 63, 0], 5).await;
    assert_eq!(acked(&mut ann, 800).await, Some(5));
    seen(&mut bob, 800).await;
    let built = [
        ([2, 62, 0], state("air")),
        ([3, 63, 0], state("stone")),
        ([0, 63, 3], state_of("oak_door[facing=south,half=lower]")),
        ([0, 64, 3], state_of("oak_door[facing=south,half=upper]")),
        ([-3, 64, 0], state("torch")),
    ];
    assert_blocks(&ann, &built);
    assert_blocks(&bob, &built);

    // Without its support the torch breaks, and without one half the door does.
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [-3, 63, 0],
        6,
    )
    .await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [0, 64, 3], 7).await;
    assert_eq!(acked(&mut ann, 800).await, Some(7));
    seen(&mut bob, 800).await;
    let broken = [
        ([-3, 63, 0], state("air")),
        ([-3, 64, 0], state("air")),
        ([0, 63, 3], state("air")),
        ([0, 64, 3], state("air")),
    ];
    assert_blocks(&bob, &broken);
    drop((ann, bob));
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    assert_blocks(&ann, &broken);
    assert_blocks(&ann, &built[..2]);
    instance.shutdown().await;
}

#[tokio::test]
async fn survival_digging_takes_the_break_time() {
    let instance = start(&world("survival", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    let at = [2, 62, 0];
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, at, 1).await;
    dig(&mut ann, PlayerActionKind::StopDestroyBlock, at, 2).await;
    assert_eq!(acked(&mut ann, 600).await, Some(2));
    assert_blocks(&ann, &[(at, state("dirt"))]);

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, at, 3).await;
    // Dirt takes 15 ticks by hand.
    seen(&mut ann, 1_000).await;
    dig(&mut ann, PlayerActionKind::StopDestroyBlock, at, 4).await;
    assert_eq!(acked(&mut ann, 600).await, Some(4));
    assert_blocks(&ann, &[(at, state("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_a_dig_and_a_placement() {
    common::logs::capture();
    // `test:hands` cancels what happens at x > 50.
    let dir = only("test:hands", "");
    let config = plugins::config(&dir, &world("creative", 50.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [52, 62, 0],
        1,
    )
    .await;
    place(&mut ann, "stone", [52, 62, 1], 2).await;
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [48, 62, 0],
        3,
    )
    .await;
    place(&mut ann, "stone", [48, 62, 2], 4).await;
    assert_eq!(acked(&mut ann, 800).await, Some(4));
    let (air, stone) = (state("air"), state("stone"));
    assert_blocks(
        &ann,
        &[
            ([52, 62, 0], stone),
            ([52, 63, 1], air),
            ([48, 62, 0], air),
            ([48, 63, 2], stone),
        ],
    );
    instance.shutdown().await;
}
