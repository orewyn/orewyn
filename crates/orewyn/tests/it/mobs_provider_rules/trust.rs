//! Cats and ocelots of a plugin's mobs (`test:herd`): salmon tames a cat, which sits, and
//! cod wins the trust of an ocelot, which gets no owner.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::plugins;
use crate::common::worlds::{entity_kind, join, others_until};
use crate::mobs_taming::{TAMED, flags};

/// The flags of a sitting tamed cat.
const SITS_TAMED: i8 = TAMED | 0x01;
/// The flag of an ocelot that trusts.
const TRUSTING: u8 = 18;
/// The entity event of an ocelot that came to trust.
const TRUSTS: i8 = 41;

async fn world() -> (Instance, TestClient) {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\n\
                  generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
                  spawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// Summons a mob of `kind` beside Ann, has her use `item` on it, and gives what she saw
/// until `done` holds.
async fn offered(
    instance: &Instance,
    ann: &mut TestClient,
    [kind, item]: [&str; 2],
    done: impl Fn(&[Other], i32) -> bool,
) -> Vec<Other> {
    instance.command(&format!("give Ann {item}"));
    instance.command(&format!("summon {kind} 1.5 63 0.5 {{}}"));
    let wanted = entity_kind(kind);
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    };
    let got = others_until(ann, |got| spawned(got).is_some()).await;
    let mob = spawned(&got).unwrap();
    ann.use_entity(mob, InteractionHand::MainHand)
        .await
        .unwrap();
    others_until(ann, |got| done(got, mob)).await
}

#[tokio::test]
async fn salmon_tames_a_wild_cat_which_sits() {
    let (instance, mut ann) = world().await;
    // It eats salmon too, so a wild one that was fed instead would not be tamed.
    offered(&instance, &mut ann, ["cat", "salmon"], |got, cat| {
        flags(got, cat) == Some(SITS_TAMED)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn cod_wins_the_trust_of_an_ocelot() {
    let (instance, mut ann) = world().await;
    offered(&instance, &mut ann, ["ocelot", "cod"], |got, ocelot| {
        let trusting = got.iter().any(|o| match o {
            Other::Described { id, values } if *id == ocelot => values
                .iter()
                .any(|v| matches!(v, (TRUSTING, EntityDataValue::Boolean { value: true }))),
            _ => false,
        });
        trusting && got.contains(&Other::Signalled(ocelot, TRUSTS))
    })
    .await;
    instance.shutdown().await;
}
