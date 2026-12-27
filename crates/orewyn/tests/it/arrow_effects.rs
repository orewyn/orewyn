//! Tipped and spectral arrows give their effects, out of a dispenser, a bow and a crossbow
//! (issue #1158).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{
    BlockFace, DataComponent, InteractionHand, PlayerActionKind, PotionContents,
};
use orewyn::protocol::{PrefixedVec, VarInt};
use orewyn::tools::testclient::{Effected, TestClient};

use crate::bows::shoot;
use crate::common;
use common::building::{HOTBAR, item, joined, providers, registry_id, start, world};
use common::clients::only;
use common::{logs, plugins};

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;
/// An eighth of the three minutes of the potion of swiftness.
const TIPPED_SWIFTNESS: i32 = 450;
const GLOW: i32 = 200;

/// The duration with which `effect` started, if it did.
fn started(got: &[Effected], effect: &str) -> Option<i32> {
    let wanted = registry_id("mob_effect", effect);
    got.iter().find_map(|e| match *e {
        Effected::Started {
            effect, duration, ..
        } if effect == wanted => Some(duration),
        _ => None,
    })
}

/// Bob four blocks east of a dispenser that holds `stack`, which is then powered.
async fn dispensed_at_bob(stack: &str) -> Vec<Effected> {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(5.5, 63.0, 0.5).await.unwrap();
    instance.command(&format!(
        "setblock 1 63 0 dispenser[facing=east]{{Items:[{{Slot:0b,count:1,{stack}}}]}}"
    ));
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    instance.command("setblock 0 63 0 redstone_block");
    let got = bob.effected_for(Duration::from_millis(1000)).await.unwrap();
    instance.shutdown().await;
    got
}

#[tokio::test]
async fn a_dispensed_tipped_arrow_gives_an_eighth_of_its_potion() {
    let got = dispensed_at_bob(
        "id:\"minecraft:tipped_arrow\",\
         components:{\"minecraft:potion_contents\":{potion:\"minecraft:swiftness\"}}",
    )
    .await;
    assert_eq!(started(&got, "speed"), Some(TIPPED_SWIFTNESS), "{got:?}");
}

#[tokio::test]
async fn a_dispensed_spectral_arrow_makes_its_victim_glow() {
    let got = dispensed_at_bob("id:\"minecraft:spectral_arrow\"").await;
    assert_eq!(started(&got, "glowing"), Some(GLOW), "{got:?}");
}

/// Ann in survival with `weapon` in her hand and one `arrow`, of `potion` when it has one,
/// and Bob six blocks to the east.
async fn pair(
    weapon: &str,
    arrow: &str,
    potion: Option<&str>,
) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    instance.command("gamemode creative Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    let contents = potion.map(|potion| DataComponent::PotionContents {
        value: PotionContents {
            potion: Some(VarInt(registry_id("potion", potion))),
            custom_color: None,
            custom_effects: PrefixedVec::default(),
            custom_name: None,
        },
    });
    ann.set_creative_stack(HOTBAR, item(weapon), 1, Vec::new())
        .await
        .unwrap();
    ann.set_creative_stack(HOTBAR + 1, item(arrow), 1, contents.into_iter().collect())
        .await
        .unwrap();
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    instance.command("gamemode survival Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    bob.others_for(Duration::from_millis(100)).await.unwrap();
    (instance, ann, bob)
}

#[tokio::test]
async fn a_bow_shoots_a_tipped_arrow_with_its_effect() {
    let (instance, mut ann, mut bob) = pair("bow", "tipped_arrow", Some("swiftness")).await;
    shoot(&mut ann, (EAST, -2.0), 1300).await;
    let got = bob.effected_for(Duration::from_millis(800)).await.unwrap();
    assert_eq!(started(&got, "speed"), Some(TIPPED_SWIFTNESS), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_crossbow_loads_and_shoots_a_spectral_arrow() {
    let (instance, mut ann, mut bob) = pair("crossbow", "spectral_arrow", None).await;
    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 1)
        .await
        .unwrap();
    ann.seen_for(Duration::from_millis(1600)).await.unwrap();
    ann.dig(
        PlayerActionKind::ReleaseUseItem,
        [0, 0, 0],
        BlockFace::Down,
        0,
    )
    .await
    .unwrap();
    ann.seen_for(Duration::from_millis(600)).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (EAST, 0.0), 2)
        .await
        .unwrap();
    let got = bob.effected_for(Duration::from_millis(800)).await.unwrap();
    assert_eq!(started(&got, "glowing"), Some(GLOW), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tipped_arrow_that_stuck_for_long_is_a_plain_one() {
    let (instance, mut ann, mut bob) = pair("bow", "tipped_arrow", Some("swiftness")).await;
    // Behind Ann, so that the arrow sticks where nobody picks it up.
    shoot(&mut ann, (90.0, 10.0), 1300).await;
    // Vanilla takes the effects after 30 seconds in a block.
    ann.seen_for(Duration::from_secs(33)).await.unwrap();
    let mut x = 0.5;
    while x > -40.0 {
        x -= 0.8;
        ann.move_to(x, 63.0, 0.5).await.unwrap();
        ann.seen_for(Duration::from_millis(60)).await.unwrap();
    }
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    ann.others_for(Duration::from_millis(500)).await.unwrap();
    bob.fought_for(Duration::from_millis(100)).await.unwrap();
    shoot(&mut ann, (EAST, -2.0), 1300).await;
    let got = bob.effected_for(Duration::from_millis(800)).await.unwrap();
    assert_eq!(started(&got, "speed"), None, "{got:?}");
    assert!(
        got.iter().any(|e| matches!(e, Effected::Health(_))),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_arrow_gives_no_effects() {
    logs::capture();
    let dir = only("test:sturdy");
    // Its own file: by default every test would share one.
    let ops = dir.path.join("ops.json");
    let settings = format!("ops-file = {ops:?}\n{}", world("survival", 0.5, None));
    let config = plugins::config(&dir, &settings);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(5.5, 63.0, 0.5).await.unwrap();
    // The plugin cancels the damage of operators.
    instance.command("op Bob");
    let got = shot_by_dispenser(&instance, &mut bob).await;
    assert_eq!(started(&got, "speed"), None, "{got:?}");
    // The same shot reaches him, and counts once nothing cancels it.
    instance.command("deop Bob");
    let got = shot_by_dispenser(&instance, &mut bob).await;
    assert_eq!(started(&got, "speed"), Some(TIPPED_SWIFTNESS), "{got:?}");
    instance.shutdown().await;
}

/// Shoots one arrow of swiftness at Bob and returns what it gave him.
async fn shot_by_dispenser(instance: &Instance, bob: &mut TestClient) -> Vec<Effected> {
    // A new dispenser each time, with its one arrow.
    instance.command("setblock 0 63 0 air");
    instance.command("setblock 1 63 0 air");
    instance.command(
        "setblock 1 63 0 dispenser[facing=east]{Items:[{Slot:0b,count:1,\
         id:\"minecraft:tipped_arrow\",\
         components:{\"minecraft:potion_contents\":{potion:\"minecraft:swiftness\"}}}]}",
    );
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    instance.command("setblock 0 63 0 redstone_block");
    bob.effected_for(Duration::from_millis(1000)).await.unwrap()
}
