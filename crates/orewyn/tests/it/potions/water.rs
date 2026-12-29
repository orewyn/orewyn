//! A thrown water bottle on the strider of `test:herd`, a mob that water hurts (issue #2648).

use std::time::Duration;

use orewyn::tools::testclient::Other;

use super::{DOWN, hold, throw};
use crate::mobs_hurt::{next, spawned};
use crate::mobs_provider_looks::started;
use common::building::HOTBAR;

use crate::common;

#[tokio::test]
async fn a_thrown_water_bottle_hurts_a_strider_and_no_cow() {
    for kind in ["splash_potion", "lingering_potion"] {
        let dir = tempfile::tempdir().unwrap();
        let (instance, mut ann) = started(&dir.path().join("world")).await;
        ann.move_to(0.5, 63.0, 0.5).await.unwrap();
        hold(&instance, &mut ann, HOTBAR, kind, "water").await;
        instance.command("summon strider 0.5 63 1.5");
        instance.command("summon cow 1.5 63 0.5");
        let both = |s: &[Other]| !spawned(s, "strider").is_empty() && !spawned(s, "cow").is_empty();
        let mut seen = next(&mut ann, both).await;
        let (strider, cow) = (spawned(&seen, "strider")[0], spawned(&seen, "cow")[0]);
        instance.command("tp @e[type=cow,limit=1] 1.5 63 0.5");
        throw(&mut ann, DOWN).await;
        seen.extend(ann.others_for(Duration::from_secs(1)).await.unwrap());
        let hurt = |id| {
            seen.iter()
                .any(|o| matches!(o, Other::Damaged(hit) if *hit == id))
        };
        assert!(hurt(strider), "{kind}: {seen:#?}");
        assert!(!hurt(cow), "{kind}: {seen:#?}");
        instance.shutdown().await;
    }
}
