//! `host:entities/any.swing`: a plugin swings the arm of a mob, a player and an armour stand,
//! and those who see it get the swing as `/swing` sends it (ADR-2856).

use crate::common::scene;
use orewyn::tools::testclient::Other;
use std::time::Duration;

use crate::common::building::start_plugins;
use crate::common::plugins;
use crate::common::worlds::join;
use crate::mobs_hurt::{config, next, spawned};

/// The swings of `entity`: whether by the off hand, the animation and the ticks.
fn swings(of: &[Other], entity: i32) -> Vec<(bool, i32, i32)> {
    of.iter()
        .filter_map(|o| match o {
            Other::Swung {
                id,
                off_hand,
                animation,
                duration,
            } if *id == entity => Some((*off_hand, *animation, *duration)),
            _ => None,
        })
        .collect()
}

/// What `any <what>` sends: the main hand whacking, the off hand stabbing, and no motion.
const CASES: [(&str, (bool, i32, i32)); 3] = [
    ("swing", (false, 1, 6)),
    ("stab", (true, 2, 20)),
    ("still", (false, 0, 1)),
];

#[tokio::test]
async fn others_and_the_player_itself_see_the_swings_that_a_plugin_asks_for() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let (mut ann, info) = join(&instance, "Ann").await;
    // A plugin summons into loaded chunks only.
    let wait = Duration::from_secs(30);
    assert!(ann.wait_for_chunks(25, wait).await.unwrap());
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    scene::summon(&instance, "armor_stand", [2.5, 63.0, 2.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "armor_stand").is_empty()).await;
    let stand = spawned(&seen, "armor_stand")[0];
    let (mut bob, _) = join(&instance, "Bob").await;
    let seen = next(&mut bob, |s| !spawned(s, "player").is_empty()).await;
    let ann_at_bob = spawned(&seen, "player")[0];

    for (what, wanted) in CASES {
        for (who, at_ann) in [("@e[type=cow]", cow), ("@e[type=armor_stand]", stand)] {
            instance.command(&format!("any {what} {who}"));
            let seen = next(&mut ann, |s| !swings(s, at_ann).is_empty()).await;
            assert_eq!(swings(&seen, at_ann), [wanted], "{what} {who}");
        }
        instance.command(&format!("any {what} Ann"));
        let seen = next(&mut bob, |s| !swings(s, ann_at_bob).is_empty()).await;
        assert_eq!(swings(&seen, ann_at_bob), [wanted], "{what}");
        let own = info.entity_id;
        let seen = next(&mut ann, |s| !swings(s, own).is_empty()).await;
        assert_eq!(swings(&seen, own), [wanted], "{what} of herself");
    }
    instance.shutdown().await;
}
