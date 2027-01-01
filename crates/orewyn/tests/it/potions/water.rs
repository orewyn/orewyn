//! A thrown water bottle on the strider of `test:herd`, a mob that water hurts (issue #2648).

use crate::common::scene;
use crate::common::worlds::no_others_for;
use orewyn::tools::testclient::Other;

use super::{DOWN, hold, throw};
use crate::mobs_hurt::{next, spawned};
use crate::mobs_provider_looks::started;
use common::building::HOTBAR;

use crate::common;
use common::worlds::others_until;

#[tokio::test]
async fn a_thrown_water_bottle_hurts_a_strider_and_no_cow() {
    for kind in ["splash_potion", "lingering_potion"] {
        let dir = tempfile::tempdir().unwrap();
        let (instance, mut ann) = started(&dir.path().join("world")).await;
        ann.move_to(0.5, 63.0, 0.5).await.unwrap();
        hold(&instance, &mut ann, HOTBAR, kind, "water").await;
        scene::summon(&instance, "strider", [0.5, 63.0, 1.5], "");
        scene::summon(&instance, "cow", [1.5, 63.0, 0.5], "");
        let both = |s: &[Other]| !spawned(s, "strider").is_empty() && !spawned(s, "cow").is_empty();
        let mut seen = next(&mut ann, both).await;
        let (strider, cow) = (spawned(&seen, "strider")[0], spawned(&seen, "cow")[0]);
        scene::teleport(&instance, "@e[type=cow,limit=1]", [1.5, 63.0, 0.5]);
        throw(&mut ann, DOWN).await;
        let hurt = |s: &[Other], id: i32| s.contains(&Other::Damaged(id));
        seen.extend(others_until(&mut ann, |s| hurt(s, strider)).await);
        assert!(hurt(&seen, strider), "{kind}: {seen:#?}");
        assert!(!hurt(&seen, cow), "{kind}: {seen:#?}");
        no_others_for(&mut ann, 1_000, |o| *o == Other::Damaged(cow)).await;
        instance.shutdown().await;
    }
}
