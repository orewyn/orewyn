//! Sheep that eat grass: a client shears a pen of them and sees one lower its head, the
//! grass go and its wool come back.

use crate::common::clock::hurry;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::building::{item, joined, start, state, with_mobs, world};
use common::mobs::{byte, dropped};
use common::templates::expect;
use common::worlds::{entity_kind, nothing_for, others_until, until, watch};

/// The metadata index of the looks of a sheep, its bit of a shorn one, and the entity event
/// of a head that goes down.
const WOOL: u8 = 18;
const SHORN: i8 = 0x10;
const EATS: i8 = 10;
/// The level event of a block that breaks.
const BROKEN: i32 = 2001;
/// So many that one of them eats within seconds.
const SHEEP: usize = 20;

struct Pen {
    instance: Instance,
    /// Holds the shears.
    ann: TestClient,
    /// Sees the entities.
    bob: TestClient,
}

/// Shorn sheep in a fenced block of stone at 2 62 0, where they find nothing to eat yet.
async fn pen() -> Pen {
    let config = with_mobs(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("give Ann shears");
    for (x, z) in [(1, 0), (3, 0), (2, -1), (2, 1)] {
        instance.command(&format!("setblock {x} 63 {z} oak_fence"));
    }
    for _ in 0..SHEEP {
        instance.command("summon sheep 2.5 63 0.5 {}");
    }
    let kind = entity_kind("sheep");
    let spawned = |got: &[Other]| -> Vec<i32> {
        let of = |o: &Other| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        };
        got.iter().filter_map(of).collect()
    };
    let got = others_until(&mut bob, |got| spawned(got).len() == SHEEP).await;
    let sheep = spawned(&got);
    for &one in &sheep {
        ann.use_entity(one, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    others_until(&mut bob, |got| {
        sheep
            .iter()
            .all(|&s| byte(got, s, WOOL).is_some_and(|wool| wool & SHORN != 0))
    })
    .await;
    Pen { instance, ann, bob }
}

/// The first sheep that lowered its head and has its wool again.
fn regrown(got: &[Other]) -> Option<i32> {
    got.iter().find_map(|o| match o {
        Other::Signalled(id, EATS) if byte(got, *id, WOOL) == Some(0) => Some(*id),
        _ => None,
    })
}

/// Waits for a bite and returns the sheep that took it.
async fn bite(pen: &mut Pen) -> i32 {
    let got = others_until(&mut pen.bob, |got| regrown(got).is_some()).await;
    regrown(&got).unwrap()
}

/// Waits for a bite, and for Ann to be told that `block` broke at `at`.
async fn breaks(pen: &mut Pen, at: (i32, i32, i32), block: &str) -> i32 {
    let sheep = bite(pen).await;
    let block = i32::try_from(state(block).unwrap()).unwrap();
    let broken = |s: &Seen| matches!(s, Seen::LevelEvent(BROKEN, of, data, _) if *of == at && *data == block);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let told = until(&mut pen.ann, read, |got| got.iter().any(broken)).await;
    assert!(told.iter().any(broken), "{told:?}");
    sheep
}

#[tokio::test]
async fn a_shorn_sheep_eats_a_grass_block_and_can_be_shorn_again() {
    let mut pen = pen().await;
    pen.instance.command("setblock 2 62 0 grass_block");
    let sheep = breaks(&mut pen, (2, 62, 0), "grass_block").await;

    expect(&mut pen.ann, [2, 62, 0], "minecraft:dirt").await;
    assert_eq!(pen.ann.block_at(2, 62, 0), state("dirt"));

    pen.ann
        .use_entity(sheep, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = watch(&pen.instance, &mut pen.bob, |got| !dropped(got).is_empty()).await;
    let wool = dropped(&got);
    assert!(!wool.is_empty(), "{got:?}");
    assert!(wool.iter().all(|&w| w == item("white_wool")), "{got:?}");
    pen.instance.shutdown().await;
}

#[tokio::test]
async fn a_sheep_eats_the_short_grass_that_it_stands_in() {
    hurry();
    let mut pen = pen().await;
    pen.instance.command("setblock 2 62 0 dirt");
    pen.instance.command("setblock 2 63 0 short_grass");
    breaks(&mut pen, (2, 63, 0), "short_grass").await;

    expect(&mut pen.ann, [2, 63, 0], "minecraft:air").await;
    assert_eq!(pen.ann.block_at(2, 63, 0), state("air"));
    pen.instance.shutdown().await;
}

#[tokio::test]
async fn without_mob_griefing_the_grass_stays_and_the_wool_comes_back() {
    hurry();
    let mut pen = pen().await;
    pen.instance.command("gamerule mob_griefing false");
    pen.instance.command("setblock 2 62 0 grass_block");
    bite(&mut pen).await;

    let broken = |s: &Seen| matches!(s, Seen::LevelEvent(BROKEN, ..));
    nothing_for(&mut pen.ann, 500, broken).await;
    assert_eq!(pen.ann.block_at(2, 62, 0), state("grass_block"));
    pen.instance.shutdown().await;
}
