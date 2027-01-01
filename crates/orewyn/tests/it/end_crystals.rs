//! Players place end crystals and set them off (issue #1279).

use crate::common::clock;
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Fought, Other, ShownEntity, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, passes, seen_until_ack, world};
use common::movement::PATIENCE;
use common::scene;
use common::worlds::{entity_kind, join, messages_until, others_until, seen, stays, until, watch};

use crate::mobs_hurt::spawned;

/// The entity data index of the plate under a crystal, which shows unless it says not.
const SHOW_BOTTOM: u8 = 9;

fn crystals(client: &TestClient) -> Vec<ShownEntity> {
    let kind = entity_kind("end_crystal");
    client
        .entities()
        .filter(|e| e.kind == kind)
        .cloned()
        .collect()
}

/// Uses a crystal on top of the block at `at`, and waits until that is handled.
async fn put(client: &mut TestClient, at: [i32; 3], sequence: i32) {
    client
        .set_creative_slot(HOTBAR, item("end_crystal"))
        .await
        .unwrap();
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
    seen_until_ack(client, sequence).await;
}

/// Waits until the client is shown `count` crystals, each with its plate off.
async fn shown(client: &mut TestClient, count: usize) {
    let ready = |c: &TestClient| {
        let all = crystals(c);
        all.len() == count && all.iter().all(|e| e.metadata.contains_key(&SHOW_BOTTOM))
    };
    let deadline = clock::now() + PATIENCE;
    while !ready(client) && clock::now() < deadline {
        seen(client, 100).await;
    }
    assert_eq!(crystals(client).len(), count, "{:#?}", crystals(client));
}

/// Waits until the console has run what it was told before.
async fn ran(instance: &Instance, client: &mut TestClient) {
    scene::tell(instance, "Ann", "caught up");
    let said = messages_until(client, "caught up", PATIENCE).await;
    assert_eq!(said.last().map(String::as_str), Some("caught up"));
}

#[tokio::test]
async fn a_hit_crystal_explodes_and_takes_the_next_one_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::block(&instance, [0, 63, 2], "obsidian");
    scene::block(&instance, [3, 63, 2], "bedrock");
    passes(&mut ann, [0, 63, 2], "obsidian").await;
    passes(&mut ann, [3, 63, 2], "bedrock").await;
    // Stone holds none.
    put(&mut ann, [1, 62, 2], 1).await;
    stays(&mut ann, 500, |c| crystals(c).is_empty()).await;
    put(&mut ann, [0, 63, 2], 2).await;
    shown(&mut ann, 1).await;
    put(&mut ann, [3, 63, 2], 3).await;
    shown(&mut ann, 2).await;
    // No second one stands where one is.
    put(&mut ann, [0, 63, 2], 4).await;
    stays(&mut ann, 500, |c| crystals(c).len() == 2).await;
    let placed = crystals(&ann);
    assert_eq!(placed.len(), 2, "{placed:#?}");
    let off = Some(&EntityDataValue::Boolean { value: false });
    assert_eq!(placed[0].metadata.get(&SHOW_BOTTOM), off);
    drop(ann);
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The entities arrive with their chunks, so nothing may wait for the chunks and skip them.
    let both = |got: &[Other]| spawned(got, "end_crystal").len() >= 2;
    let got = watch(&instance, &mut ann, both).await;
    let ids = spawned(&got, "end_crystal");
    assert_eq!(ids.len(), 2, "saved and shown again: {got:?}");
    let mut saved: Vec<_> = crystals(&ann).iter().map(|c| c.position).collect();
    saved.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(saved, [(0.5, 64.0, 2.5), (3.5, 64.0, 2.5)]);
    ann.attack(ids[0]).await.unwrap();
    let gone = |got: &[Other]| {
        let removed = |id| {
            got.iter()
                .any(|o| matches!(o, Other::Removed(all) if all.contains(id)))
        };
        got.iter().any(|o| matches!(o, Other::Exploded { .. })) && ids.iter().all(removed)
    };
    let got = watch(&instance, &mut ann, gone).await;
    let radii: Vec<f32> = got
        .iter()
        .filter_map(|o| match o {
            Other::Exploded { radius, .. } => Some(*radius),
            _ => None,
        })
        .collect();
    assert_eq!(
        radii,
        [6.0],
        "one explosion, the other only breaks: {got:?}"
    );
    assert!(crystals(&ann).is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn an_arrow_sets_off_a_crystal_that_hurts_the_shooter() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::block(&instance, [0, 63, 10], "obsidian");
    scene::give(&instance, "Ann", "end_crystal", 1);
    ran(&instance, &mut ann).await;
    passes(&mut ann, [0, 63, 10], "obsidian").await;
    // Out of reach of the hand of a player, so it is put there from near.
    ann.move_to(0.5, 63.0, 7.5).await.unwrap();
    ann.use_item_on([0, 63, 10], BlockFace::Up, 1)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| !spawned(got, "end_crystal").is_empty()).await;
    assert_eq!(spawned(&got, "end_crystal").len(), 1, "{got:?}");
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::give(&instance, "Ann", "bow", 1);
    scene::give(&instance, "Ann", "arrow", 1);
    ran(&instance, &mut ann).await;
    // South and a little up, as the arrow falls on the way.
    ann.use_item(InteractionHand::MainHand, (0.0, -3.0), 2)
        .await
        .unwrap();
    // The bow draws by the ticks of the instance, which a busy machine runs late.
    let ticks = instance.kernel_stats();
    let drawn = ticks.ticks() + 26;
    while ticks.ticks() < drawn {
        seen(&mut ann, 100).await;
    }
    ann.dig(
        PlayerActionKind::ReleaseUseItem,
        [0, 0, 0],
        BlockFace::Down,
        0,
    )
    .await
    .unwrap();
    let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let done = |got: &[Fought]| got.contains(&Fought::Exploded) && got.iter().any(hurt);
    let got = until(&mut ann, read, done).await;
    assert!(got.contains(&Fought::Exploded), "{got:?}");
    assert!(got.iter().any(hurt), "{got:?}");
    instance.shutdown().await;
}
