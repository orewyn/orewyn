//! What a hand gets from the dragon egg, a beehive, a copper golem statue and a pumpkin: what a
//! client sees.

use crate::common;

use crate::mobs_hurt::next;
use common::building::{
    HOTBAR, assert_blocks, dig, inventory, item, joined, passes, seen_until_ack, start, state_of,
    world,
};
use common::worlds::{entity_kind, seen_until, stays, watch};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The block beside the player, on the floor.
const AT: [i32; 3] = [2, 63, 0];
/// The level event of the dragon egg's trail.
const TRAIL: i32 = 2015;

async fn with_block(mode: &str, block: &str) -> (Instance, TestClient) {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command(&format!("setblock 2 63 0 {block}"));
    passes(&mut ann, AT, block).await;
    (instance, ann)
}

/// Uses `name` on the block and returns the kinds of the entities that appear, once `items`
/// items are among them.
async fn use_on_block(
    instance: &Instance,
    ann: &mut TestClient,
    name: &str,
    items: usize,
) -> Vec<i32> {
    ann.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    let item = entity_kind("item");
    let of_items = |o: &&Other| matches!(o, Other::Spawned { kind, .. } if *kind == item);
    let got = watch(instance, ann, |got| {
        got.iter().filter(of_items).count() >= items
    })
    .await;
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_punched_dragon_egg_jumps_away() {
    let (instance, mut ann) = with_block("survival", "dragon_egg").await;
    assert_blocks(&ann, &[(AT, state_of("dragon_egg"))]);
    // An egg that jumps straight up falls back to where it was.
    instance.command("setblock 2 64 0 stone");
    passes(&mut ann, [2, 64, 0], "stone").await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, AT, 1).await;
    let trail = |s: &Seen| matches!(s, Seen::LevelEvent(TRAIL, (2, 63, 0), ..));
    let air = state_of("air");
    let got = seen_until(&mut ann, |c, got| {
        got.iter().any(trail) && c.block_at(AT[0], AT[1], AT[2]) == air
    })
    .await;
    assert!(got.iter().any(trail), "{got:?}");
    assert_blocks(&ann, &[(AT, state_of("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn shears_take_honeycomb_from_a_full_beehive() {
    let (instance, mut ann) = with_block("creative", "beehive[honey_level=5]").await;
    let spawned = use_on_block(&instance, &mut ann, "shears", 3).await;
    let combs = spawned.iter().filter(|k| **k == entity_kind("item"));
    assert_eq!(combs.count(), 3, "{spawned:?}");
    let empty = state_of("beehive[facing=north,honey_level=0]");
    seen_until(&mut ann, |c, _| c.block_at(AT[0], AT[1], AT[2]) == empty).await;
    assert_blocks(&ann, &[(AT, empty)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn shears_carve_a_pumpkin_and_its_seeds_drop() {
    let (instance, mut ann) = with_block("creative", "pumpkin").await;
    // Another item leaves it whole.
    ann.set_creative_slot(HOTBAR, item("stick")).await.unwrap();
    ann.use_item_on(AT, BlockFace::West, 1).await.unwrap();
    seen_until_ack(&mut ann, 1).await;
    let pumpkin = state_of("pumpkin");
    stays(&mut ann, 500, |a| {
        a.block_at(AT[0], AT[1], AT[2]) == pumpkin
    })
    .await;

    ann.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    ann.use_item_on(AT, BlockFace::West, 2).await.unwrap();
    let seed = entity_kind("item");
    let seeds = |got: &[Other]| {
        let item = |o: &&Other| matches!(o, Other::Spawned { kind, .. } if *kind == seed);
        got.iter().filter(item).count() >= 4
    };
    next(&mut ann, seeds).await;
    passes(&mut ann, AT, "carved_pumpkin[facing=west]").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pumpkin_carved_from_above_faces_the_player() {
    let (instance, mut ann) = with_block("creative", "pumpkin").await;
    ann.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    // Ann looks south, so the face looks north.
    passes(&mut ann, AT, "carved_pumpkin[facing=north]").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_axe_wakes_the_golem_of_a_copper_statue() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // A random tick would weather the statue, and the axe would then scrape it instead.
    instance.command("gamerule random_tick_speed 0");
    instance.command("setblock 2 63 0 copper_golem_statue");
    ann.set_creative_slot(HOTBAR, item("iron_axe"))
        .await
        .unwrap();
    passes(&mut ann, AT, "copper_golem_statue").await;
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    // A busy machine answers later than any fixed window.
    let golem = entity_kind("copper_golem");
    next(&mut ann, |s| {
        s.iter()
            .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == golem))
    })
    .await;
    passes(&mut ann, AT, "air").await;
    assert_blocks(&ann, &[(AT, state_of("air"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn pouring_powder_snow_leaves_the_empty_bucket() {
    let (instance, mut ann) = with_block("creative", "stone").await;
    ann.set_creative_slot(HOTBAR, item("powder_snow_bucket"))
        .await
        .unwrap();
    // The answer comes once the instance has taken the slot.
    ann.request_statistics().await.unwrap();
    let answered = |s: &Seen| matches!(s, Seen::Statistics(_));
    seen_until(&mut ann, |_, got| got.iter().any(answered)).await;
    instance.command("gamemode survival Ann");
    let survival = |s: &Seen| matches!(s, Seen::GameMode(0));
    seen_until(&mut ann, |_, got| got.iter().any(survival)).await;
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    let above = [AT[0], AT[1] + 1, AT[2]];
    let snow = state_of("powder_snow");
    let bucket = item("bucket");
    let got = seen_until(&mut ann, |c, got| {
        let held = inventory(got).and_then(|s| s.at(36)).map(|s| s.item);
        held == Some(bucket) && c.block_at(above[0], above[1], above[2]) == snow
    })
    .await;
    let held = inventory(&got).and_then(|s| s.at(36)).map(|s| s.item);
    assert_eq!(held, Some(bucket), "{got:?}");
    assert_blocks(&ann, &[(above, snow)]);
    instance.shutdown().await;
}
