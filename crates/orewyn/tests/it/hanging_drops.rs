//! The game rule `entity_drops` and what hangs: with it off, a broken frame or painting leaves
//! no item, as in vanilla.

mod breaks;

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, EntityDataValue, InteractionHand, ItemStack,
};
use orewyn::tools::testclient::{Other, Seen};

use crate::common;
use crate::common::clock::InGame;
use common::answers::seen_until;
use common::building::{item, joined, start, world};
use common::inventory::Player;
use common::mobs::{dropped, removed};
use common::worlds::{entity_kind, no_others_for, nothing_for, others_until};

/// What Bob saw of one hit of Ann's, until `done` holds for it. No item appears after that.
async fn hit(
    ann: &mut Player,
    bob: &mut Player,
    id: i32,
    done: impl Fn(&[Other]) -> bool,
) -> Vec<Other> {
    ann.client.attack(id).await.unwrap();
    let got = others_until(&mut bob.client, done).await;
    no_others_for(&mut bob.client, 500, |o| matches!(o, Other::Spawned { .. })).await;
    got
}

/// Whether the client was told that the frame holds an item, or with `full` off none.
fn holds(got: &[Other], frame: i32, full: bool) -> bool {
    got.iter().any(|o| match o {
        Other::Described { id, values } if *id == frame => values.iter().any(|(_, v)| {
            matches!(v, EntityDataValue::ItemStack { value }
                if matches!(value, ItemStack::Stack { .. }) == full)
        }),
        _ => false,
    })
}

/// Whether Ann heard a sound whose name ends in `end`.
fn sound(s: &Seen, end: &str) -> bool {
    matches!(s, Seen::PlayedSound { name, .. } if name.ends_with(end))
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
    let wanted = entity_kind(name);
    let find = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    };
    let got = others_until(&mut bob.client, |got| find(got).is_some()).await;
    ann.until(|a| a.own.total(item(name)) == 0).await;
    let spawned = find(&got);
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
    others_until(&mut bob.client, |got| holds(got, frame, true)).await;
    let painting = hang(&instance, (&mut ann, &mut bob), ("painting", [1, 63, 2])).await;
    instance.command("gamerule entity_drops false");
    ann.client
        .seen_in(Duration::from_millis(500))
        .await
        .unwrap();

    // The first hit takes the item out of the frame, and the second breaks the frame.
    let got = hit(&mut ann, &mut bob, frame, |got| holds(got, frame, false)).await;
    assert!(holds(&got, frame, false), "{got:?}");
    assert!(dropped(&got).is_empty(), "{got:?}");
    let got = hit(&mut ann, &mut bob, frame, |got| removed(got, frame)).await;
    assert!(removed(&got, frame), "{got:?}");
    assert!(dropped(&got).is_empty(), "{got:?}");
    let broke = |got: &[Seen]| got.iter().any(|s| sound(s, "item_frame.break"));
    let heard = seen_until(&mut ann.client, broke).await;
    assert!(broke(&heard), "{heard:?}");

    // Vanilla breaks a painting without a sound, too.
    let got = hit(&mut ann, &mut bob, painting, |got| removed(got, painting)).await;
    assert!(removed(&got, painting), "{got:?}");
    assert!(dropped(&got).is_empty(), "{got:?}");
    nothing_for(&mut ann.client, 500, |s| sound(s, "painting.break")).await;
    instance.shutdown().await;
}
