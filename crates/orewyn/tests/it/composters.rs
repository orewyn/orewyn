//! Composters and cakes for a survival player and for hoppers: the items that go in, the bone
//! meal that comes out, and the slices that feed.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use crate::common::building::{hold_in_survival, item, joined, start, state_of, world};
use crate::common::inventory::{Player, some};

/// Within reach, and close enough for Ann to pick up what drops from it.
const AT: [i32; 3] = [1, 63, 0];
/// The screen slot of the first hotbar slot with a hopper open: its 5 slots, then 27.
const HOPPER_HOTBAR: i16 = 32;

/// Ann in survival with `count` of `name` in the first hotbar slot.
async fn ann(instance: &Instance, name: &str, count: i32) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    hold_in_survival(instance, &mut ann, name, count, Vec::new()).await;
    ann.client.select_slot(0).await.unwrap();
    ann.wait(400).await;
    ann
}

/// How many of `name` Ann carries.
fn carries(ann: &Player, name: &str) -> i32 {
    let held = ann.own.slots.iter().filter(|s| s.1.item == item(name));
    held.map(|s| s.1.count).sum()
}

async fn click(ann: &mut Player, at: [i32; 3]) {
    ann.use_on(at).await;
    ann.wait(400).await;
}

fn block(ann: &Player, [x, y, z]: [i32; 3]) -> Option<u32> {
    ann.client.block_at(x, y, z)
}

#[tokio::test]
async fn pies_fill_a_composter_and_a_click_takes_the_bone_meal() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance, "pumpkin_pie", 8).await;
    instance.command("setblock 1 63 0 composter");
    ann.wait(400).await;
    for _ in 0..7 {
        click(&mut ann, AT).await;
    }
    // Full, and ripe a second later.
    ann.until(|ann| block(ann, AT) == state_of("composter[level=8]"))
        .await;
    assert_eq!(carries(&ann, "pumpkin_pie"), 1);
    click(&mut ann, AT).await;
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
    ann.wait(500).await;
    ann.use_on([2, 65, 0]).await;
    ann.wait(400).await;
    let window = ann.window();
    ann.click(window, HOPPER_HOTBAR, 0, ContainerInput::QuickMove)
        .await;
    ann.close().await;
    // 7 pies fill it, it ripens, the bone meal goes down and the last pie goes in.
    ann.wait(6_000).await;
    assert_eq!(
        block(&ann, [2, 64, 0]),
        state_of("composter[level=1]"),
        "{:?}",
        ann.own
    );
    ann.use_on([2, 63, 0]).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("bone_meal", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hungry_player_eats_a_cake_and_takes_the_candle_off_a_candle_cake() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("gamemode survival Ann");
    instance.command("setblock 1 63 0 cake");
    ann.wait(500).await;
    // A full player takes no slice.
    click(&mut ann, AT).await;
    assert_eq!(block(&ann, AT), state_of("cake"));
    instance.command("effect give Ann hunger 2 255");
    ann.wait(2_500).await;
    click(&mut ann, AT).await;
    assert_eq!(block(&ann, AT), state_of("cake[bites=1]"));

    instance.command("setblock 1 63 0 candle_cake");
    ann.wait(500).await;
    click(&mut ann, AT).await;
    assert_eq!(block(&ann, AT), state_of("cake[bites=1]"));
    // The candle hops out of the cake to any side and lands up to 1.7 blocks from its middle,
    // which is further than a player reaches: from the four corners Ann reaches all of it.
    let corners = ["2.4 63 1.4", "0.6 63 1.4", "0.6 63 -0.4", "2.4 63 -0.4"];
    for corner in corners.iter().cycle().take(40) {
        if carries(&ann, "candle") == 0 {
            instance.command(&format!("tp Ann {corner}"));
            ann.wait(750).await;
        }
    }
    assert_eq!(carries(&ann, "candle"), 1);
    instance.shutdown().await;
}
