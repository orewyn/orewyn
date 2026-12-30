//! How far a use of an entity reaches: vanilla's margin, as for an attack, and the wider one
//! of a screen that stays open (issue #2207).

use crate::common::answers::seen_until;
use crate::common::building::handled;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, DataComponent, InteractionHand,
};
use orewyn::tools::testclient::{Seen, TestClient};

use super::range::longer_reach;
use super::still_cow;
use crate::common::barriers::command_seen;
use crate::common::building::{HOTBAR, item, joined, start};
use crate::common::worlds::nothing_for;
use crate::mobs_hurt::{config, next, spawned};

/// Ann in survival at x = 0.5, and a cow whose middle is at x = 5.5: 4.6 from the eyes, past
/// the range of 3 and within the margin of 3.
async fn beside_cow() -> (Instance, TestClient, i32) {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let cow = still_cow(&instance, &mut ann).await;
    (instance, ann, cow)
}

/// The same with a chest minecart on a rail, whose box is 4.6 from the eyes too.
async fn beside_cart() -> (Instance, TestClient, i32) {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 5 63 0 rail");
    hold(&instance, &mut ann, "chest_minecart", Vec::new()).await;
    command_seen(&instance, &mut ann, "gamemode creative Ann").await;
    ann.use_item_on([5, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = next(&mut ann, |s| !spawned(s, "chest_minecart").is_empty()).await;
    let cart = spawned(&got, "chest_minecart")[0];
    command_seen(&instance, &mut ann, "gamemode survival Ann").await;
    (instance, ann, cart)
}

/// Moves Ann so that the cart is `away` blocks farther than from where she joined.
async fn step_back(instance: &Instance, ann: &mut TestClient, away: f64) -> Vec<Seen> {
    let tp = format!("tp Ann {} 63 0.5", 0.5 - away);
    command_seen(instance, ann, &tp).await
}

fn screen_opened(s: &Seen) -> bool {
    matches!(s, Seen::ScreenOpened { .. })
}

/// Expects that using `entity` opens a screen.
async fn opens(ann: &mut TestClient, entity: i32) {
    ann.use_entity(entity, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = seen_until(ann, |got| got.iter().any(screen_opened)).await;
    assert!(got.iter().any(screen_opened), "{got:?}");
}

/// Expects that using `entity` opens no screen.
async fn stays_shut(ann: &mut TestClient, entity: i32) {
    ann.use_entity(entity, InteractionHand::MainHand)
        .await
        .unwrap();
    nothing_for(ann, 600, screen_opened).await;
}

/// Takes `component` in hand, in survival.
async fn hold(
    instance: &Instance,
    ann: &mut TestClient,
    name: &str,
    component: Vec<DataComponent>,
) {
    command_seen(instance, ann, "gamemode creative Ann").await;
    ann.set_creative_stack(HOTBAR, item(name), 1, component)
        .await
        .unwrap();
    handled(ann).await;
    command_seen(instance, ann, "gamemode survival Ann").await;
}

#[tokio::test]
async fn a_screen_opens_past_the_clients_range_and_stays_open_a_block_farther() {
    let (instance, mut ann, cart) = beside_cart().await;
    opens(&mut ann, cart).await;
    // 6.4 away, past the margin of a use and within the 4 of an open screen.
    let got = step_back(&instance, &mut ann, 1.8).await;
    assert!(!got.contains(&Seen::MenuClosed), "{got:?}");
    nothing_for(&mut ann, 600, |s| *s == Seen::MenuClosed).await;
    // 7.6 away. The screen may close in a later tick than the command, so no mark follows it.
    instance.command("tp Ann -2.5 63 0.5");
    let got = seen_until(&mut ann, |got| got.contains(&Seen::MenuClosed)).await;
    assert!(got.contains(&Seen::MenuClosed), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn creative_mode_reaches_two_blocks_farther() {
    let (instance, mut ann, cart) = beside_cart().await;
    // 7.1 from the eyes: past 6, within 8.
    step_back(&instance, &mut ann, 2.5).await;
    stays_shut(&mut ann, cart).await;
    command_seen(&instance, &mut ann, "gamemode creative Ann").await;
    opens(&mut ann, cart).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_attribute_modifier_of_the_held_item_adds_to_the_range_of_a_use() {
    let (instance, mut ann, cart) = beside_cart().await;
    hold(&instance, &mut ann, "stick", vec![longer_reach(4.0)]).await;
    // 8.1 from the eyes: within the range of 3, the 4 of the item and the margin of 3.
    step_back(&instance, &mut ann, 3.5).await;
    opens(&mut ann, cart).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_past_the_clients_range_is_milked() {
    let (instance, mut ann, cow) = beside_cow().await;
    hold(&instance, &mut ann, "bucket", Vec::new()).await;
    ann.use_entity(cow, InteractionHand::MainHand)
        .await
        .unwrap();
    let milk = item("milk_bucket");
    let filled = |s: &Seen| matches!(s, Seen::Screen(s) if s.slots.iter().any(|(_, stack)| stack.item == milk));
    let got = seen_until(&mut ann, |got| got.iter().any(filled)).await;
    assert!(got.iter().any(filled), "{got:?}");
    instance.shutdown().await;
}
