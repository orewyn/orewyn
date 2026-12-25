//! A broken block gives an item that keeps what its block entity held (issue #1087).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

use crate::common;
use common::building::{dig, item, joined, start, world};
use common::inventory::Player;

const BANNER: &str =
    r#"white_banner{patterns:[{pattern:"minecraft:stripe_top",color:"red"}],CustomName:"Flag"}"#;
const CHEST: &str = r#"chest{CustomName:"Loot"}"#;
const HEAD: &str = r#"player_head{profile:{name:"Notch",id:[I;1,2,3,4]}}"#;

async fn ann_in(instance: &Instance) -> Player {
    let mut client = joined(instance, "Ann").await;
    client.move_to(0.5, 63.0, 0.5).await.unwrap();
    let mut ann = Player::new(client);
    instance.command("give Ann netherite_axe");
    ann.until(|p| p.own.at(36).is_some()).await;
    ann
}

/// Breaks the block at `at`, walks to where it was and waits for `name`. Returns the
/// components of the stacks that Ann then has.
async fn take(ann: &mut Player, at: [i32; 3], name: &str) -> String {
    let start = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start, at, 1).await;
    ann.wait(4_000).await;
    let stop = PlayerActionKind::StopDestroyBlock;
    dig(&mut ann.client, stop, at, 2).await;
    ann.until_acked(2).await;
    ann.client.move_to(2.5, 63.0, 0.5).await.unwrap();
    let id = item(name);
    ann.until(|p| (37..45).any(|s| p.own.at(s).is_some_and(|got| got.item == id)))
        .await;
    format!("{:?}", ann.own.components)
}

/// Sets `block`, breaks it in survival and returns what the item that Ann gets keeps.
async fn broken(block: &str, name: &str) -> String {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_in(&instance).await;
    instance.command(&format!("setblock 2 63 0 {block}"));
    ann.wait(300).await;
    let kept = take(&mut ann, [2, 63, 0], name).await;
    instance.shutdown().await;
    kept
}

#[tokio::test]
async fn a_banner_keeps_its_patterns_and_name() {
    let kept = broken(BANNER, "white_banner").await;
    for want in ["BannerPatterns", "CustomName", "Flag"] {
        assert!(kept.contains(want), "{want}: {kept}");
    }
}

#[tokio::test]
async fn a_chest_keeps_its_name() {
    let kept = broken(CHEST, "chest").await;
    assert!(kept.contains("Loot"), "{kept}");
}

#[tokio::test]
async fn a_head_keeps_its_profile() {
    let kept = broken(HEAD, "player_head").await;
    assert!(kept.contains("Notch"), "{kept}");
}

#[tokio::test]
async fn a_banner_whose_support_goes_keeps_its_patterns() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_in(&instance).await;
    instance.command("setblock 2 63 0 dirt");
    instance.command(&format!("setblock 2 64 0 {BANNER}"));
    ann.wait(300).await;
    let kept = take(&mut ann, [2, 63, 0], "white_banner").await;
    assert!(kept.contains("BannerPatterns"), "{kept}");
    instance.shutdown().await;
}
