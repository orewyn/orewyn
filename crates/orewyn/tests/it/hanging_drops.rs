//! The game rule `entity_drops` and what hangs: with it off, a broken frame or painting leaves
//! no item, as in vanilla.

mod breaks;

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, Seen};

use crate::common;
use crate::common::clock::InGame;
use common::building::{item, joined, start, world};
use common::inventory::Player;
use common::mobs::{dropped, removed};
use common::worlds::entity_kind;

/// Ann, the items that Bob saw appear, and the sounds that Ann heard after one hit.
async fn hit(ann: &mut Player, bob: &mut Player, id: i32) -> (Vec<Other>, Vec<String>) {
    ann.client.attack(id).await.unwrap();
    let got = bob.client.others_in(Duration::from_secs(1)).await.unwrap();
    let heard = ann
        .client
        .seen_in(Duration::from_millis(500))
        .await
        .unwrap();
    let heard = heard.into_iter().filter_map(|s| match s {
        Seen::PlayedSound { name, .. } => Some(name),
        _ => None,
    });
    (got, heard.collect())
}

/// Gives Ann one `name`, uses it on the north face of the block at `at`, and returns the
/// entity that Bob sees appear.
pub(crate) async fn hang(
    instance: &Instance,
    (ann, bob): (&mut Player, &mut Player),
    (name, at): (&str, [i32; 3]),
) -> i32 {
    instance.command(&format!("setblock {} {} {} stone", at[0], at[1], at[2]));
    instance.command(&format!("give Ann {name}"));
    ann.until(|a| a.own.total(item(name)) == 1).await;
    ann.client
        .use_item_on(at, BlockFace::North, 1)
        .await
        .unwrap();
    let got = bob.client.others_in(Duration::from_secs(1)).await.unwrap();
    ann.until(|a| a.own.total(item(name)) == 0).await;
    let wanted = entity_kind(name);
    let spawned = got.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    });
    spawned.unwrap_or_else(|| panic!("no {name}: {got:?}"))
}

#[tokio::test]
async fn with_entity_drops_off_nothing_that_hangs_leaves_an_item() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = Player::new(joined(&instance, "Bob").await);
    let frame = hang(&instance, (&mut ann, &mut bob), ("item_frame", [0, 63, 2])).await;
    instance.command("give Ann diamond");
    ann.until(|a| a.own.total(item("diamond")) == 1).await;
    ann.client
        .use_entity(frame, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|a| a.own.total(item("diamond")) == 0).await;
    let painting = hang(&instance, (&mut ann, &mut bob), ("painting", [1, 63, 2])).await;
    instance.command("gamerule entity_drops false");
    ann.client
        .seen_in(Duration::from_millis(500))
        .await
        .unwrap();

    // The first hit takes the item out of the frame, and the second breaks the frame.
    let (got, _) = hit(&mut ann, &mut bob, frame).await;
    assert!(dropped(&got).is_empty(), "{got:?}");
    let (got, heard) = hit(&mut ann, &mut bob, frame).await;
    assert!(removed(&got, frame), "{got:?}");
    assert!(dropped(&got).is_empty(), "{got:?}");
    assert!(
        heard.iter().any(|s| s.ends_with("item_frame.break")),
        "{heard:?}"
    );

    // Vanilla breaks a painting without a sound, too.
    let (got, heard) = hit(&mut ann, &mut bob, painting).await;
    assert!(removed(&got, painting), "{got:?}");
    assert!(dropped(&got).is_empty(), "{got:?}");
    assert!(
        !heard.iter().any(|s| s.ends_with("painting.break")),
        "{heard:?}"
    );
    instance.shutdown().await;
}
