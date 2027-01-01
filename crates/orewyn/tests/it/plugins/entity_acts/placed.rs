//! `place-hanging`, `edit-stand` and `break-hanging`, on an item frame on a wall.

use crate::common::clock::hurry;
use crate::common::scene;

use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, EntityDataValue, InteractionHand, ItemStack,
};

use super::{instance_with, player, told};
use crate::common;
use common::building::item;
use common::inventory::Player;
use common::mobs::removed;
use common::plugins;
use common::worlds::{entity_kind, no_others_for, others_until};

/// The wall block that the frame hangs on.
const WALL: [i32; 3] = [0, 63, 2];

/// Ann with a frame before a wall, and Bob who watches.
async fn wall(id: &str) -> (Instance, Player, Player, plugins::Dir) {
    let (instance, dir) = instance_with(id).await;
    let mut ann = player(&instance, "Ann", 0.5).await;
    let bob = player(&instance, "Bob", 2.5).await;
    scene::block(&instance, [0, 63, 2], "stone");
    scene::give(&instance, "Ann", "item_frame", 1);
    ann.until(|a| a.own.total(item("item_frame")) == 1).await;
    (instance, ann, bob, dir)
}

async fn hang(ann: &mut Player) {
    ann.client
        .use_item_on(WALL, BlockFace::North, 1)
        .await
        .unwrap();
}

fn frame(seen: &[Other]) -> Option<i32> {
    let wanted = entity_kind("item_frame");
    seen.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    })
}

/// The frame that Ann hangs, as Bob sees it.
async fn hung(ann: &mut Player, bob: &mut Player) -> i32 {
    hang(ann).await;
    let got = others_until(&mut bob.client, |got| frame(got).is_some()).await;
    frame(&got).unwrap()
}

/// Whether the item in the frame was shown to be `name`.
fn shows(seen: &[Other], frame: i32, name: &str) -> bool {
    let wanted = item(name);
    seen.iter().any(|o| {
        matches!(o, Other::Described { id, values } if *id == frame && values.iter().any(|(_, v)| {
            matches!(v, EntityDataValue::ItemStack { value: ItemStack::Stack { item, .. } }
                if item.0 == wanted)
        }))
    })
}

/// What Bob sees until the frame is shown to hold `name`.
async fn filled(bob: &mut Player, frame: i32, name: &str) {
    let got = others_until(&mut bob.client, |got| shows(got, frame, name)).await;
    assert!(shows(&got, frame, name), "{got:?}");
}

/// Ann holds a diamond where the frame was.
async fn hold_diamond(instance: &Instance, ann: &mut Player) {
    scene::give(instance, "Ann", "diamond", 1);
    ann.until(|a| a.own.total(item("diamond")) == 1).await;
}

async fn use_frame(ann: &mut Player, frame: i32) {
    ann.client
        .use_entity(frame, InteractionHand::MainHand)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_frame_is_hung_filled_and_broken_and_each_is_heard() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = wall("test:entity-acts-see").await;
    let id = hung(&mut ann, &mut bob).await;
    told(&mut ann, &["place-hanging minecraft:item_frame"]).await;

    hold_diamond(&instance, &mut ann).await;
    use_frame(&mut ann, id).await;
    filled(&mut bob, id, "diamond").await;
    told(&mut ann, &["stand put minecraft:diamond"]).await;

    // A hit takes the item first, and the next one the frame.
    ann.client.attack(id).await.unwrap();
    told(&mut ann, &["stand take minecraft:diamond"]).await;
    ann.client.attack(id).await.unwrap();
    let got = others_until(&mut bob.client, |got| removed(got, id)).await;
    assert!(removed(&got, id), "{got:?}");
    told(&mut ann, &["break-hanging"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_frame_is_not_hung() {
    let (instance, mut ann, mut bob, _dir) = wall("test:entity-acts-stop").await;
    hang(&mut ann).await;
    ann.synced().await;
    let spawned = |o: &Other| frame(std::slice::from_ref(o)).is_some();
    no_others_for(&mut bob.client, 1000, spawned).await;
    ann.stays(300, |a| a.own.total(item("item_frame")) == 1)
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_kept_frame_keeps_its_item_and_stays() {
    let (instance, mut ann, mut bob, _dir) = wall("test:entity-acts-keep").await;
    let id = hung(&mut ann, &mut bob).await;
    // Empty, it may be hit, but not broken.
    ann.client.attack(id).await.unwrap();
    ann.synced().await;
    let gone = |o: &Other| removed(std::slice::from_ref(o), id);
    no_others_for(&mut bob.client, 1000, gone).await;

    hold_diamond(&instance, &mut ann).await;
    use_frame(&mut ann, id).await;
    filled(&mut bob, id, "diamond").await;
    ann.client.attack(id).await.unwrap();
    use_frame(&mut ann, id).await;
    ann.synced().await;
    let changed = |o: &Other| gone(o) || matches!(o, Other::Described { id: of, .. } if *of == id);
    no_others_for(&mut bob.client, 1000, changed).await;
    instance.shutdown().await;
}
