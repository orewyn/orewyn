//! Blocks fall as in vanilla, tick by tick, and a client sees
//! them: it gets a falling entity, then the block where that landed, also over a restart.

mod recorded;
mod water;

use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{
    assert_blocks, dig, item, joined, place, start, state, with_mobs, world,
};
use crate::common::mobs::{dropped, removed as gone, spawned as mobs};
use crate::common::worlds::{entity_kind, others};

/// The falling blocks among them: entity ID, height and block state.
fn spawned(got: &[Other]) -> Vec<(i32, f64, i32)> {
    let falling = entity_kind("falling_block");
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned {
                id,
                kind,
                position,
                data,
                ..
            } if *kind == falling => Some((*id, position.1, *data)),
            _ => None,
        })
        .collect()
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
    assert!(gone(&got, id), "{got:?}");
    assert_blocks(&ann, &[([2, 66, 0], Some(0)), ([2, 64, 0], state("torch"))]);
    assert_eq!(dropped(&got), [item("sand")], "{got:?}");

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
    assert!(gone(&got, id), "{got:?}");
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
    assert!(!gone(&got, id), "{got:?}");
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
    assert!(gone(&got, id), "{got:?}");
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

/// The items that drop when the blocks of `setup` are set in this order.
async fn drops_of(setup: &[&str]) -> Vec<i32> {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for command in setup {
        instance.command(command);
    }
    let got = others(&mut ann, 3000).await;
    assert!(!spawned(&got).is_empty(), "{got:?}");
    instance.shutdown().await;
    dropped(&got)
}

#[tokio::test]
async fn an_icicle_that_cannot_land_drops_itself() {
    let icicle = "setblock 3 70 0 icicle[vertical_direction=down,thickness=tip]";
    let got = drops_of(&["setblock 3 71 0 stone", icicle, "setblock 3 71 0 air"]).await;
    assert_eq!(got, [item("icicle")]);
}

#[tokio::test]
async fn nothing_drops_where_entities_drop_nothing() {
    let got = drops_of(&[
        "gamerule entity_drops false",
        "setblock 3 63 0 torch",
        "setblock 3 68 0 sand",
    ])
    .await;
    assert_eq!(got, Vec::<i32>::new());
}

#[tokio::test]
async fn suspicious_sand_breaks_without_a_drop() {
    let got = drops_of(&["setblock 3 68 0 suspicious_sand"]).await;
    assert_eq!(got, Vec::<i32>::new());
}

#[tokio::test]
async fn a_falling_anvil_kills_a_cow() {
    let instance = start(&with_mobs(&world("creative", 0.5, None)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Walls, so that the cow stays where the anvil comes down.
    instance.command("fill 2 63 -1 4 64 1 glass");
    instance.command("fill 3 63 0 3 64 0 air");
    instance.command("summon cow 3.5 63 0.5");
    let got = others(&mut ann, 1000).await;
    assert_eq!(mobs(&got, "cow"), 1, "{got:?}");
    let cow = entity_kind("cow");
    let id = got.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == cow => Some(*id),
        _ => None,
    });
    // Seven blocks: two for each after the first, more than the 10 that a cow has.
    instance.command("setblock 3 70 0 anvil");
    let got = others(&mut ann, 4000).await;
    assert!(gone(&got, id.unwrap()), "{got:?}");
    instance.shutdown().await;
}
