//! The rules of a plugin's mobs (`test:herd`): a client sees a sheep give what the plugin's
//! shearing rule names, and a wolf tamed by the first bone and healed by beef. Without a plugin,
//! a sheep gives its wool. The mobs of `#fall_damage_immune` land unhurt.

mod armor;
mod dispense;
mod healing;
mod trust;

use crate::common::clock::ticks_pass;
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_taming;
use common::building::item;
use common::mobs::dropped;
use common::plugins;
use common::worlds::{entity_kind, join, no_others_for, others_until};

async fn world(mobs: &str) -> (Instance, TestClient) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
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
    scene::give(instance, "Ann", "shears", 1);
    scene::summon(instance, "sheep", [1.5, 63.0, 0.5], "{}");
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
    scene::clear(&instance, "Ann");
    // A scene takes effect after its tick: else it could take the bones of `tame` too.
    ticks_pass(&instance, 2).await;
    // The one bone that `tame` gives is enough, as the rule says one use in one.
    mobs_taming::tame(&instance, &mut ann, "").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_a_plugin_a_white_sheep_gives_white_wool() {
    let (instance, mut ann) = world("").await;
    let wool = shorn(&instance, &mut ann).await;
    assert!(
        !wool.is_empty() && wool.iter().all(|&w| w == item("white_wool")),
        "{wool:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn no_mob_of_the_fall_immune_tag_is_hurt_by_a_fall() {
    const IMMUNE: [&str; 5] = ["cat", "ocelot", "iron_golem", "snow_golem", "copper_golem"];
    let (instance, mut ann) = world("test:herd").await;
    // The cow falls from the same height, so its hurt says that all have landed.
    let kinds: Vec<&str> = IMMUNE.into_iter().chain(["cow"]).collect();
    for (at, kind) in kinds.iter().enumerate() {
        let x = f64::from(u8::try_from(at * 2).unwrap()) + 0.5;
        scene::summon(&instance, kind, [x, 75.0, 4.5], "");
    }
    let spawned = |got: &[Other], name: &str| {
        let wanted = entity_kind(name);
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    };
    let mut seen = others_until(&mut ann, |got| {
        kinds.iter().all(|kind| spawned(got, kind).is_some())
    })
    .await;
    let cow = spawned(&seen, "cow").unwrap();
    seen.extend(others_until(&mut ann, |got| got.contains(&Other::Damaged(cow))).await);
    let immune = IMMUNE.map(|kind| spawned(&seen, kind));
    let hurt = |o: &Other| matches!(o, Other::Damaged(id) if immune.contains(&Some(*id)));
    seen.extend(no_others_for(&mut ann, 1_000, hurt).await);
    for kind in IMMUNE {
        let id = spawned(&seen, kind).unwrap();
        assert!(!seen.contains(&Other::Damaged(id)), "{kind}: {seen:#?}");
    }
    instance.shutdown().await;
}
