//! The spiders of `test:herd`, as a client sees them climb a wall.

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::started;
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
    instance.command("summon spider -2.5 63 3.5");
    instance.command("summon cave_spider 3.5 63 3.5");
    let seen = next(&mut ann, |s| {
        spawned(s, "spider").len() == 1 && spawned(s, "cave_spider").len() == 1
    })
    .await;
    // Far higher than a jump. Its chunk is loaded once a mob is seen in it.
    instance.command("fill -8 63 7 8 67 15 stone");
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
