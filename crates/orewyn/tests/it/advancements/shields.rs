//! A blow that a shield blocks earns its advancement (issue #3730).

use std::path::Path;

use orewyn::protocol::generated::types::InteractionHand;
use serde_json::{Value, json};

use super::shots::{has_of_pack, pack};
use crate::bows::shoot;
use crate::common::building::{joined, world};
use crate::common::folders::vanilla_advancements;
use crate::common::scene;
use crate::common::worlds::seen;

/// Towards positive x and towards negative x.
const EAST: f32 = -90.0;
const WEST: f32 = 90.0;

/// Whether any player did vanilla's `story/deflect_arrow`.
fn deflected(folder: &Path) -> bool {
    let files = std::fs::read_dir(folder.join("players/advancements")).unwrap();
    files
        .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
        .map(|text| serde_json::from_str::<Value>(&text).unwrap())
        .any(|saved| {
            saved["minecraft:story/deflect_arrow"]["criteria"]["deflected_projectile"].is_string()
        })
}

/// Ann shoots Bob, who faces the arrow with a shield in hand, which is up if `raised`.
async fn shot_at_a_shield(folder: &Path, raised: bool) {
    vanilla_advancements(folder);
    pack(folder, &[("hurt", "entity_hurt_player", json!({}))]);
    let instance = scene::start(&world("survival", 0.5, Some(folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    scene::give(&instance, "Ann", "bow", 1);
    scene::give(&instance, "Ann", "arrow", 1);
    scene::give(&instance, "Bob", "shield", 1);
    seen(&mut ann, 600).await;
    seen(&mut bob, 300).await;
    bob.look(WEST, 0.0).await.unwrap();
    if raised {
        bob.use_item(InteractionHand::MainHand, (WEST, 0.0), 1)
            .await
            .unwrap();
    }
    tokio::join!(shoot(&mut ann, (EAST, -2.0), 1_200), seen(&mut bob, 1_200));
    tokio::join!(seen(&mut ann, 800), seen(&mut bob, 800));
    drop((ann, bob));
    instance.shutdown().await;
}

#[tokio::test]
async fn an_arrow_that_a_shield_blocks_earns_deflect_arrow() {
    for raised in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("world");
        shot_at_a_shield(&folder, raised).await;
        // Either way the arrow reached Bob.
        assert!(has_of_pack(&folder, "hurt"), "raised: {raised}");
        assert_eq!(deflected(&folder), raised);
    }
}
