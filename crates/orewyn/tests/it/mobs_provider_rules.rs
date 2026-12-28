//! The rules of a plugin's mobs (`test:herd`): a client sees a sheep give what the plugin's
//! shearing rule names, and a wolf tamed by the first bone. Without a plugin, a sheep gives
//! its wool.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod trust;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_taming;
use common::building::item;
use common::mobs::dropped;
use common::plugins;
use common::worlds::{entity_kind, join, others_until};

async fn world(mobs: &str) -> (Instance, TestClient) {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let config = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"{mobs}\"\n\
         spawn = [0.5, 63.0, 0.5]\n"
    );
    let instance = plugins::start(&dir, &config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// Shears a new sheep, and gives the items that it drops.
async fn shorn(instance: &Instance, ann: &mut TestClient) -> Vec<i32> {
    instance.command("give Ann shears");
    instance.command("summon sheep 1.5 63 0.5 {}");
    let kind = entity_kind("sheep");
    let sheep = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    let got = others_until(ann, |got| sheep(got).is_some()).await;
    ann.use_entity(sheep(&got).unwrap(), InteractionHand::MainHand)
        .await
        .unwrap();
    let got = others_until(ann, |got| !dropped(got).is_empty()).await;
    dropped(&got)
}

#[tokio::test]
async fn the_plugin_says_what_shears_take_and_how_often_a_bone_tames() {
    let (instance, mut ann) = world("test:herd").await;
    assert_eq!(shorn(&instance, &mut ann).await, [item("carved_pumpkin")]);
    instance.command("clear Ann");
    // The one bone that `tame` gives is enough, as the rule says one use in one.
    mobs_taming::tame(&instance, &mut ann, "").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_a_plugin_a_white_sheep_gives_white_wool() {
    let (instance, mut ann) = world("vanilla:mobs").await;
    let wool = shorn(&instance, &mut ann).await;
    assert!(
        !wool.is_empty() && wool.iter().all(|&w| w == item("white_wool")),
        "{wool:?}"
    );
    instance.shutdown().await;
}
