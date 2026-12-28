//! Dolphins run by the plugin of a world's mobs (`test:herd`): a client sees them swim and leap
//! out of the water, and sees none of them flop or drown as a fish does.

use std::time::Duration;

use orewyn::tools::testclient::Other;

use super::at;
use super::axolotl::{pool, started};
use crate::common::clock::InGame;
use crate::mobs_hurt::{next, spawned};

#[tokio::test]
async fn a_dolphin_holds_its_breath_swims_and_leaps() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started("creative", &dir.path().join("world")).await;
    instance.command("summon dolphin -2.5 63 0.5");
    let mut seen = next(&mut ann, |s| spawned(s, "dolphin").len() == 1).await;
    let dry = spawned(&seen, "dolphin")[0];
    // The mob shows that the chunks are there to be filled.
    pool(&instance, &mut ann).await;
    instance.command("summon dolphin 5.5 61 0.5");
    let before = seen.clone();
    seen.extend(
        crate::common::worlds::others_until(&mut ann, |got| {
            spawned(&[&before, got].concat(), "dolphin").len() == 2
        })
        .await,
    );
    let swimmer = spawned(&seen, "dolphin")[1];
    // Longer than a land mob lasts under water, or a fish out of it.
    let quiet = ann.others_in(Duration::from_secs(22)).await.unwrap();
    let harmed = quiet.iter().any(|o| match o {
        Other::Damaged(_) => true,
        Other::Removed(ids) => ids.contains(&dry) || ids.contains(&swimmer),
        _ => false,
    });
    assert!(!harmed, "{quiet:#?}");
    // Nor does the one on land flop about.
    let flopped = at(&quiet, dry).is_some_and(|p| p.1 > 63.1);
    assert!(!flopped, "{quiet:#?}");

    instance.command("give Ann compass");
    next(&mut ann, |got| at(got, swimmer).is_some_and(|p| p.2 > 2.0)).await;

    instance.command("clear Ann");
    instance.command("give Ann feather");
    // The pool's water ends just under 63.
    next(&mut ann, |got| at(got, swimmer).is_some_and(|p| p.1 > 63.5)).await;
    instance.shutdown().await;
}
