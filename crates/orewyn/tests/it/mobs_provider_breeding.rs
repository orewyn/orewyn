//! Babies of two types: a client feeds the horse and the donkey of `test:herd` and sees a
//! mule born. A horse and a cow, which the plugin names as mates with no baby, have none. Its
//! sniffers drop an egg instead of a baby.

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::looting::dropped;
use crate::mobs_hurt::spawned;
use crate::statistics::Screen;
use common::plugins;
use common::worlds::{join, others_nothing_for, others_until};

/// The index of the baby flag, and the entity event of the hearts.
const BABY: u8 = 16;
const HEARTS: i8 = 18;

async fn world() -> (Instance, TestClient) {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
        game-mode = \"survival\"\ngenerator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
        mobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// Summons a horse and a mob of the type `other`, and feeds both. Returns what Ann has seen
/// once both show hearts.
async fn fed(instance: &Instance, ann: &mut TestClient, other: &str) -> Vec<Other> {
    instance.command("give Ann golden_carrot 8");
    instance.command("summon horse 2.5 63 1.5 {}");
    instance.command(&format!("summon {other} 2.5 63 -0.5 {{}}"));
    let mut seen = others_until(ann, |got| {
        !spawned(got, "horse").is_empty() && !spawned(got, other).is_empty()
    })
    .await;
    let parents = [spawned(&seen, "horse")[0], spawned(&seen, other)[0]];
    for parent in parents {
        ann.use_entity(parent, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    let got = others_until(ann, |got| {
        parents
            .iter()
            .all(|&p| got.contains(&Other::Signalled(p, HEARTS)))
    })
    .await;
    seen.extend(got);
    seen
}

#[tokio::test]
async fn a_horse_and_a_donkey_of_a_plugin_have_a_mule() {
    let (instance, mut ann) = world().await;
    let mut seen = fed(&instance, &mut ann, "donkey").await;
    let young = (BABY, EntityDataValue::Boolean { value: true });
    let born = |got: &[Other]| {
        spawned(got, "mule").first().is_some_and(|mule| {
            got.iter().any(|o| {
                matches!(o, Other::Described { id, values }
                    if id == mule && values.contains(&young))
            })
        })
    };
    if !born(&seen) {
        let before = seen.clone();
        seen.extend(others_until(&mut ann, |got| born(&[&before, got].concat())).await);
    }
    assert_eq!(spawned(&seen, "mule").len(), 1, "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pair_with_no_baby_of_the_plugin_has_none() {
    let (instance, mut ann) = world().await;
    let mut seen = fed(&instance, &mut ann, "cow").await;
    let born = |o: &Other| {
        let of = |kind| !spawned(std::slice::from_ref(o), kind).is_empty();
        ["horse", "cow", "mule"].into_iter().any(of)
    };
    seen.extend(others_nothing_for(&mut ann, 3_000, born).await);
    for kind in ["horse", "cow"] {
        assert_eq!(spawned(&seen, kind).len(), 1, "{seen:#?}");
    }
    assert!(spawned(&seen, "mule").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn two_sniffers_of_a_plugin_drop_an_egg_and_have_no_baby() {
    let (instance, mut ann) = world().await;
    instance.command("give Ann torchflower_seeds 8");
    instance.command("summon sniffer 2.5 63 1.5 {}");
    instance.command("summon sniffer 2.5 63 -0.5 {}");
    let mut seen = others_until(&mut ann, |got| spawned(got, "sniffer").len() == 2).await;
    let parents = spawned(&seen, "sniffer");
    for &parent in &parents {
        ann.use_entity(parent, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    let before = seen.clone();
    let hearts = |got: &[Other], parent| {
        let hearts = Other::Signalled(parent, HEARTS);
        got.iter().filter(|&o| *o == hearts).count()
    };
    seen.extend(
        others_until(&mut ann, |got| {
            let all = [&before, got].concat();
            dropped(&all, "sniffer_egg") > 0
                && !spawned(&all, "experience_orb").is_empty()
                && parents.iter().all(|&parent| hearts(&all, parent) >= 2)
        })
        .await,
    );
    // Both rest: they take no more food.
    for &parent in &parents {
        ann.use_entity(parent, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    let more = |o: &Other| {
        let one = std::slice::from_ref(o);
        dropped(one, "sniffer_egg") > 0
            || !spawned(one, "sniffer").is_empty()
            || parents.iter().any(|&parent| hearts(one, parent) > 0)
    };
    seen.extend(others_nothing_for(&mut ann, 3_000, more).await);

    assert_eq!(dropped(&seen, "sniffer_egg"), 1, "{seen:#?}");
    assert_eq!(spawned(&seen, "sniffer").len(), 2, "{seen:#?}");
    // Hearts when fed, and hearts again with the egg.
    for &parent in &parents {
        assert_eq!(hearts(&seen, parent), 2, "{seen:#?}");
    }
    let statistics = Screen::ask(&mut ann).await;
    assert_eq!(statistics.custom("animals_bred"), Some(1));
    instance.shutdown().await;
}
