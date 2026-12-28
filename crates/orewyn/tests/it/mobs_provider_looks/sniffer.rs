//! A sniffer run by the plugin of a world's mobs (`test:herd`): a client sees it dig and rise.

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{started, value};
use crate::mobs_hurt::{next, spawned};

/// The index of the state of a sniffer.
const STATE: u8 = 18;
/// The numbers of digging and rising.
const DIGGING: i32 = 5;
const RISING: i32 = 6;

fn shows(seen: &[Other], mob: i32, state: i32) -> bool {
    matches!(
        value(seen, mob, STATE),
        Some(EntityDataValue::SnifferState { value }) if value.0 == state
    )
}

#[tokio::test]
async fn a_sniffer_shows_the_state_that_the_plugin_set() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    instance.command("summon sniffer 1.5 63 2.5");
    let seen = next(&mut ann, |s| !spawned(s, "sniffer").is_empty()).await;
    let sniffer = spawned(&seen, "sniffer")[0];
    for (item, state) in [("feather", DIGGING), ("bone", RISING)] {
        instance.command("clear Ann");
        instance.command(&format!("give Ann {item}"));
        next(&mut ann, |got| shows(got, sniffer, state)).await;
    }
    instance.shutdown().await;
}
