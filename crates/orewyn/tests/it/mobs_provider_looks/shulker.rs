//! A shulker that the plugin of a world's mobs (`test:herd`) puts on a wall and opens.

use orewyn::protocol::generated::types::{BlockFace, EntityDataValue};
use orewyn::tools::testclient::Other;

use super::{started, value};
use crate::mobs_hurt::{next, spawned};

/// The indices of the side that it sits on and of how far it peeks.
const FACE: u8 = 16;
const PEEK: u8 = 17;

/// Whether the shulker of `seen` is on a north wall and peeks this far.
fn on_the_wall(seen: &[Other], peeks: i8) -> bool {
    let Some(&mob) = spawned(seen, "shulker").first() else {
        return false;
    };
    matches!(
        value(seen, mob, FACE),
        Some(EntityDataValue::Direction {
            value: BlockFace::North
        })
    ) && matches!(
        value(seen, mob, PEEK),
        Some(EntityDataValue::Byte { value }) if *value == peeks
    )
}

#[tokio::test]
async fn a_client_sees_a_shulker_on_a_wall_open_and_shut() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    // In the air, where it stays: nothing moves it.
    instance.command("summon shulker 2.5 66 2.5");
    let mut seen = next(&mut ann, |s| !spawned(s, "shulker").is_empty()).await;
    instance.command("give Ann feather");
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            on_the_wall(&[before.as_slice(), s].concat(), 100)
        })
        .await,
    );
    instance.command("clear Ann");
    instance.command("give Ann bone");
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            on_the_wall(&[before.as_slice(), s].concat(), 0)
        })
        .await,
    );
    let mob = spawned(&seen, "shulker")[0];
    let moved = seen
        .iter()
        .any(|o| matches!(o, Other::Moved { id, position, .. } if *id == mob && position.1 < 65.9));
    assert!(!moved, "{seen:#?}");
    instance.shutdown().await;
}
