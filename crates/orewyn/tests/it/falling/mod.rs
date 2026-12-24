//! Blocks fall as in vanilla, tick by tick (`cargo xtask falling-record`), and a client sees
//! them: it gets a falling entity, then the block where that landed, also over a restart.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod recorded;

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{assert_blocks, dig, joined, place, start, state, world};

/// What the client is told about entities in the next `ms` milliseconds.
async fn others(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// The falling blocks among them: entity ID, height and block state.
fn spawned(got: &[Other]) -> Vec<(i32, f64, i32)> {
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned {
                id, position, data, ..
            } => Some((*id, position.1, *data)),
            _ => None,
        })
        .collect()
}

fn removed(got: &[Other], id: i32) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
}

/// Puts `block` under sand on a pillar at x = 2, then takes the support away.
async fn drop_sand(client: &mut TestClient, block: &str) {
    place(client, "stone", [2, 62, 0], 1).await;
    place(client, "stone", [2, 63, 0], 2).await;
    place(client, "stone", [2, 64, 0], 3).await;
    place(client, "sand", [2, 65, 0], 4).await;
    dig(client, PlayerActionKind::StartDestroyBlock, [2, 64, 0], 5).await;
    place(client, block, [2, 63, 0], 6).await;
    others(client, 500).await;
    dig(client, PlayerActionKind::StartDestroyBlock, [2, 65, 0], 7).await;
}

#[tokio::test]
async fn a_client_sees_sand_fall_and_land() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    drop_sand(&mut ann, "torch").await;
    let got = others(&mut ann, 2000).await;
    // It passes the torch's block, and breaks: the torch is not replaced.
    let sand = i32::try_from(state("sand").unwrap()).unwrap();
    let [(id, height, data)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    // The client hears of it after its first tick of gravity.
    assert_eq!((height, data), (65.96, sand));
    assert!(removed(&got, id), "{got:?}");
    assert_blocks(&ann, &[([2, 66, 0], Some(0)), ([2, 64, 0], state("torch"))]);

    place(&mut ann, "sand", [-2, 62, 0], 8).await;
    others(&mut ann, 500).await;
    assert_blocks(&ann, &[([-2, 63, 0], state("sand"))]);
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [-2, 62, 0],
        9,
    )
    .await;
    let got = others(&mut ann, 2000).await;
    let [(id, ..)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!(removed(&got, id), "{got:?}");
    assert_blocks(
        &ann,
        &[([-2, 62, 0], state("sand")), ([-2, 63, 0], Some(0))],
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_in_the_air_is_saved_and_falls_on_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // A cobweb holds it in the air for long enough to stop the instance.
    drop_sand(&mut ann, "cobweb").await;
    let got = others(&mut ann, 1000).await;
    let [(id, ..)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!(!removed(&got, id), "{got:?}");
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others(&mut ann, 3000).await;
    let [(id, height, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!(height > 64.0 && height < 65.96, "{height}");
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 64, 0], 1).await;
    let got = others(&mut ann, 3000).await;
    assert!(removed(&got, id), "{got:?}");
    assert_blocks(&ann, &[([2, 64, 0], state("sand"))]);
    drop(ann);
    instance.shutdown().await;

    // The landed block does not come back as an entity.
    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others(&mut ann, 3000).await;
    assert!(spawned(&got).is_empty(), "{got:?}");
    assert_blocks(&ann, &[([2, 64, 0], state("sand"))]);
    instance.shutdown().await;
}
