//! The spiders of `test:herd`, as a client sees them climb a wall and cross cobwebs.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{at, started};
use crate::mobs_hurt::{next, spawned};

/// Whether the spider shows that it climbs.
const FLAGS: u8 = 16;

fn showed(seen: &[Other], mob: i32, flags: i8) -> bool {
    seen.iter().any(|o| match o {
        Other::Described { id, values } if *id == mob => values.iter().any(|v| {
            v.0 == FLAGS && matches!(v.1, EntityDataValue::Byte { value } if value == flags)
        }),
        _ => false,
    })
}

#[tokio::test]
async fn a_spider_and_a_cave_spider_climb_a_wall_that_they_are_driven_into() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(&instance, "spider", [-2.5, 63.0, 3.5], "");
    scene::summon(&instance, "cave_spider", [3.5, 63.0, 3.5], "");
    let seen = next(&mut ann, |s| {
        spawned(s, "spider").len() == 1 && spawned(s, "cave_spider").len() == 1
    })
    .await;
    // Far higher than a jump. Its chunk is loaded once a mob is seen in it.
    scene::fill(&instance, [-8, 63, 7], [8, 67, 15], "stone");
    let spiders = [
        spawned(&seen, "spider")[0],
        spawned(&seen, "cave_spider")[0],
    ];
    let climbed = |s: &[Other]| {
        spiders.iter().all(|&m| {
            let on_top = s.iter().any(|o| {
                matches!(o, Other::Moved { id, position, .. }
                    if *id == m && position.2 > 8.0 && (position.1 - 68.0).abs() < 0.01)
            });
            showed(s, m, 1) && showed(s, m, 0) && on_top
        })
    };
    next(&mut ann, |s| climbed(&[seen.as_slice(), s].concat())).await;
    instance.shutdown().await;
}

/// How far south each message moved the mob, while it was among the cobwebs.
fn steps(seen: &[Other], mob: i32) -> Vec<f64> {
    let among: Vec<f64> = seen
        .iter()
        .filter_map(|o| match o {
            Other::Moved { id, position, .. } if *id == mob => Some(position.2),
            _ => None,
        })
        .filter(|z| (5.0..11.0).contains(z))
        .collect();
    among.windows(2).map(|w| w[1] - w[0]).collect()
}

#[tokio::test]
async fn a_spider_and_a_cave_spider_cross_cobwebs_at_full_speed() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(&instance, "spider", [-2.5, 63.0, -6.5], "");
    scene::summon(&instance, "cave_spider", [3.5, 63.0, -6.5], "");
    let mut seen = next(&mut ann, |s| {
        spawned(s, "spider").len() == 1 && spawned(s, "cave_spider").len() == 1
    })
    .await;
    scene::fill(&instance, [-8, 63, 4], [8, 63, 12], "cobweb");
    let spiders = [
        spawned(&seen, "spider")[0],
        spawned(&seen, "cave_spider")[0],
    ];
    let across = |s: &[Other]| {
        spiders
            .iter()
            .all(|&m| at(s, m).is_some_and(|p| p.2 > 11.0))
    };
    let rest = next(&mut ann, |s| across(&[seen.as_slice(), s].concat())).await;
    seen.extend(rest);
    for mob in spiders {
        // In a cobweb a mob makes less than 0.1 of a block in a tick.
        let steps = steps(&seen, mob);
        assert!(steps.iter().all(|&step| step > 0.15), "{steps:?}");
    }
    instance.shutdown().await;
}
