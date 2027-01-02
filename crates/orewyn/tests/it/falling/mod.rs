//! Blocks fall as in vanilla, tick by tick, and a client sees
//! them: it gets a falling entity, then the block where that landed, also over a restart.

mod recorded;
mod water;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{
    assert_blocks, dig, item, joined, passes, place, state, with_mobs, world,
};
use crate::common::mobs::{dropped, removed as gone, spawned as mobs};
use crate::common::scene;
use crate::common::scene::start;
use crate::common::worlds::{entity_kind, no_others_for, others, others_until, stays, watch};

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

/// Whether a block fell, and each that did is gone again.
fn fell(got: &[Other]) -> bool {
    let falling = spawned(got);
    !falling.is_empty() && falling.iter().all(|&(id, ..)| gone(got, id))
}

fn appears(o: &Other) -> bool {
    matches!(o, Other::Spawned { .. })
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
    let got = others_until(&mut ann, |got| fell(got) && dropped(got) == [item("sand")]).await;
    passes(&mut ann, [2, 66, 0], "air").await;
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
    no_others_for(&mut ann, 500, appears).await;

    place(&mut ann, "sand", [-2, 62, 0], 8).await;
    passes(&mut ann, [-2, 63, 0], "sand").await;
    let sand_there = |c: &TestClient| c.block_at(-2, 63, 0) == state("sand");
    stays(&mut ann, 500, sand_there).await;
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [-2, 62, 0],
        9,
    )
    .await;
    let got = others_until(&mut ann, fell).await;
    let [(id, ..)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!(gone(&got, id), "{got:?}");
    passes(&mut ann, [-2, 62, 0], "sand").await;
    no_others_for(&mut ann, 500, appears).await;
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
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let [(id, ..)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!(!gone(&got, id), "{got:?}");
    let ends = |o: &Other| appears(o) || gone(std::slice::from_ref(o), id);
    no_others_for(&mut ann, 1000, ends).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let [(id, height, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!(height > 64.0 && height < 65.96, "{height}");
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 64, 0], 1).await;
    let got = others_until(&mut ann, |got| gone(got, id)).await;
    assert!(gone(&got, id), "{got:?}");
    passes(&mut ann, [2, 64, 0], "sand").await;
    assert_blocks(&ann, &[([2, 64, 0], state("sand"))]);
    drop(ann);
    instance.shutdown().await;

    // The landed block does not come back as an entity.
    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    // The cow of `watch` comes only once entities are sent.
    let got = watch(&instance, &mut ann, |_| true).await;
    assert!(spawned(&got).is_empty(), "{got:?}");
    no_others_for(&mut ann, 3000, |o| {
        !spawned(std::slice::from_ref(o)).is_empty()
    })
    .await;
    passes(&mut ann, [2, 64, 0], "sand").await;
    assert_blocks(&ann, &[([2, 64, 0], state("sand"))]);
    instance.shutdown().await;
}

/// The items that drop after `setup`, of which `count` are expected.
async fn drops_of(setup: impl FnOnce(&Instance), count: usize) -> Vec<i32> {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    setup(&instance);
    let done = |got: &[Other]| fell(got) && dropped(got).len() >= count;
    let got = others_until(&mut ann, done).await;
    assert!(!spawned(&got).is_empty(), "{got:?}");
    assert_eq!(mobs(&got, "item"), count, "{got:?}");
    no_others_for(&mut ann, 1000, appears).await;
    instance.shutdown().await;
    dropped(&got)
}

#[tokio::test]
async fn an_icicle_that_cannot_land_drops_itself() {
    let setup = |instance: &Instance| {
        scene::block(instance, [3, 71, 0], "stone");
        let icicle = "icicle[vertical_direction=down,thickness=tip]";
        scene::block(instance, [3, 70, 0], icicle);
        scene::block(instance, [3, 71, 0], "air");
    };
    let got = drops_of(setup, 1).await;
    assert_eq!(got, [item("icicle")]);
}

#[tokio::test]
async fn nothing_drops_where_entities_drop_nothing() {
    let setup = |instance: &Instance| {
        scene::gamerule(instance, "entity_drops", false);
        scene::block(instance, [3, 63, 0], "torch");
        scene::block(instance, [3, 68, 0], "sand");
    };
    let got = drops_of(setup, 0).await;
    assert_eq!(got, Vec::<i32>::new());
}

#[tokio::test]
async fn suspicious_sand_breaks_without_a_drop() {
    let setup = |instance: &Instance| scene::block(instance, [3, 68, 0], "suspicious_sand");
    let got = drops_of(setup, 0).await;
    assert_eq!(got, Vec::<i32>::new());
}

#[tokio::test]
async fn a_falling_anvil_kills_a_cow() {
    let config = with_mobs(&world("creative", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Walls, so that the cow stays where the anvil comes down.
    scene::fill(&instance, [2, 63, -1], [4, 64, 1], "glass");
    scene::fill(&instance, [3, 63, 0], [3, 64, 0], "air");
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "");
    let got = others_until(&mut ann, |got| mobs(got, "cow") > 0).await;
    assert_eq!(mobs(&got, "cow"), 1, "{got:?}");
    let another = |o: &Other| mobs(std::slice::from_ref(o), "cow") > 0;
    no_others_for(&mut ann, 500, another).await;
    let cow = entity_kind("cow");
    let id = got.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == cow => Some(*id),
        _ => None,
    });
    // Seven blocks: two for each after the first, more than the 10 that a cow has.
    scene::block(&instance, [3, 70, 0], "anvil");
    let got = others_until(&mut ann, |got| gone(got, id.unwrap())).await;
    assert!(gone(&got, id.unwrap()), "{got:?}");
    instance.shutdown().await;
}
