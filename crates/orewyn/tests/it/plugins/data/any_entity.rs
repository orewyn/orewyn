//! The values on entities that no plugin spawned, named by their UUIDs (ADR-0471).

use crate::common::clock::hurry;
use crate::common::scene;
use std::collections::BTreeSet;

use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Dropped, Seen};

use super::{ALL, Player, order, say, start_in};
use crate::common::building::{HOTBAR, dig, item};
use crate::common::inventory::some;
use crate::common::worlds::{nothing_for, others_until};
use crate::minecarts::spawned;

/// Uses the entity and returns the UUID that the plugin names it by.
async fn mark(ann: &mut Player, entity: i32) -> String {
    ann.client
        .use_entity(entity, InteractionHand::OffHand)
        .await
        .unwrap();
    let told = ann.until_said(|_, said| !said.is_empty()).await.join("\n");
    let uuid = told.strip_prefix("marked ");
    uuid.unwrap_or_else(|| panic!("{told:?}")).to_owned()
}

/// The entity that appears next.
async fn appeared(ann: &mut Player) -> i32 {
    let got = others_until(&mut ann.client, |got| !spawned(got).is_empty()).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    id
}

fn stored(open: i64) -> String {
    format!("any [{ALL}] open Some({open})")
}

#[tokio::test]
async fn a_placed_stand_and_frame_and_a_mob_keep_their_values_over_a_restart() {
    let save = tempfile::tempdir().unwrap();
    let world = save.path().join("world");
    let (instance, mut ann, _dir) = start_in(&world, "Ann", "creative").await;
    let mut uuids = Vec::new();
    for (what, x) in [("armor_stand", 0), ("item_frame", 1)] {
        ann.client
            .set_creative_slot(HOTBAR, item(what))
            .await
            .unwrap();
        ann.client
            .use_item_on([x, 62, 2], BlockFace::Up, x + 1)
            .await
            .unwrap();
        let entity = appeared(&mut ann).await;
        uuids.push(mark(&mut ann, entity).await);
    }
    scene::summon(&instance, "cow", [-1.5, 63.0, 0.5], "");
    let cow = appeared(&mut ann).await;
    uuids.push(mark(&mut ann, cow).await);
    assert_eq!(uuids.iter().collect::<BTreeSet<_>>().len(), 3, "{uuids:?}");

    for uuid in &uuids {
        assert_eq!(say(&mut ann, &format!("uread {uuid}")).await, stored(1));
        let refused =
            "`test:data/int` belongs to test:data, which does not share it | ok".to_owned();
        assert_eq!(say(&mut ann, &format!("utry {uuid}")).await, refused);
    }
    drop(ann);
    instance.shutdown().await;

    let (instance, mut ann, _dir) = start_in(&world, "Ann", "creative").await;
    for uuid in &uuids {
        assert_eq!(say(&mut ann, &format!("uread {uuid}")).await, stored(2));
    }
    assert_eq!(
        say(&mut ann, "uread 00000000000000000000000000000001").await,
        "no entity 00000000-0000-0000-0000-000000000001 in this world"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn items_with_different_values_do_not_merge() {
    hurry();
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start_in(&save.path().join("world"), "Ann", "survival").await;
    scene::give(&instance, "Ann", "paper", 2);
    ann.until(|ann| ann.own.at(36) == some("paper", 2)).await;
    order(&mut ann, "tag").await;
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    ann.wait(1000).await;
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    // Resting items look for each other every two seconds.
    nothing_for(
        &mut ann.client,
        6000,
        |s| matches!(s, Seen::Dropped(Dropped::Item(_, stack)) if stack.count == 2),
    )
    .await;
    instance.shutdown().await;
}
