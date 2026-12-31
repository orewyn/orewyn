//! Composters for a survival player and for hoppers: the items that go in and the bone meal
//! that comes out.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use crate::common::building::{hold_in_survival, item, joined, start, state_of, world};
use crate::common::inventory::{Player, some};
use crate::common::setups::caught_up;

/// Within reach, and close enough for Ann to pick up what drops from it.
const AT: [i32; 3] = [1, 63, 0];
/// The screen slot of the first hotbar slot with a hopper open: its 5 slots, then 27.
const HOPPER_HOTBAR: i16 = 32;

/// Ann in survival with `count` of `name` in the first hotbar slot.
async fn ann(instance: &Instance, name: &str, count: i32) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    hold_in_survival(instance, &mut ann, name, count, Vec::new()).await;
    ann.client.select_slot(0).await.unwrap();
    caught_up(instance, &mut ann, "Ann").await;
    ann
}

/// How many of `name` Ann carries.
fn carries(ann: &Player, name: &str) -> i32 {
    let held = ann.own.slots.iter().filter(|s| s.1.item == item(name));
    held.map(|s| s.1.count).sum()
}

fn block(ann: &Player, [x, y, z]: [i32; 3]) -> Option<u32> {
    ann.client.block_at(x, y, z)
}

#[tokio::test]
async fn pies_fill_a_composter_and_a_click_takes_the_bone_meal() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance, "pumpkin_pie", 8).await;
    instance.command("setblock 1 63 0 composter");
    ann.until(|ann| block(ann, AT) == state_of("composter"))
        .await;
    for _ in 0..7 {
        ann.use_on(AT).await;
    }
    // Full, and ripe a second later.
    ann.until(|ann| block(ann, AT) == state_of("composter[level=8]"))
        .await;
    ann.until(|ann| carries(ann, "pumpkin_pie") == 1).await;
    assert_eq!(carries(&ann, "pumpkin_pie"), 1);
    ann.use_on(AT).await;
    ann.until(|ann| block(ann, AT) == state_of("composter"))
        .await;
    assert_eq!(block(&ann, AT), state_of("composter"));
    // The bone meal hops out in any direction; standing in the composter reaches it all.
    instance.command("tp Ann 1.5 63.2 0.5");
    // When the item is picked up depends on how fast a busy machine ticks.
    ann.until(|ann| carries(ann, "bone_meal") == 1).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn hoppers_fill_a_composter_and_take_its_bone_meal() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance, "pumpkin_pie", 8).await;
    instance.command("setblock 2 63 0 hopper");
    instance.command("setblock 2 64 0 composter");
    instance.command("setblock 2 65 0 hopper");
    ann.until(|ann| block(ann, [2, 65, 0]) == state_of("hopper"))
        .await;
    ann.use_on([2, 65, 0]).await;
    ann.until(|ann| ann.open.is_some()).await;
    let window = ann.window();
    ann.click(window, HOPPER_HOTBAR, 0, ContainerInput::QuickMove)
        .await;
    ann.close().await;
    // 7 pies fill it, it ripens, the bone meal goes down and the last pie goes in.
    // The lower hopper shows the bone meal once it is there; only then is level 1 the last pie.
    ann.use_on([2, 63, 0]).await;
    ann.until_shows(&[(0, some("bone_meal", 1))]).await;
    let last = state_of("composter[level=1]");
    ann.until(|ann| block(ann, [2, 64, 0]) == last).await;
    assert_eq!(block(&ann, [2, 64, 0]), last, "{:?}", ann.own);
    assert_eq!(ann.screen().at(0), some("bone_meal", 1));
    instance.shutdown().await;
}
