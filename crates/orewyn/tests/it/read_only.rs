//! A `read-only` world: players change it, and no byte of its folder changes.

use crate::common;

use common::building::{assert_blocks, dig, joined, place, seen_until_ack, start, state, world};
use common::worlds::files;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

#[tokio::test]
async fn a_read_only_world_takes_changes_and_writes_none() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let writable = world("creative", 0.5, Some(&folder));
    let instance = start(&writable, "stone").await;
    let ann = joined(&instance, "Ann").await;
    drop(ann);
    instance.shutdown().await;
    let before = files(&folder);

    let read_only = format!("{writable}read-only = true\n");
    let instance = start(&read_only, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 62, 0], 1).await;
    place(&mut ann, "stone", [3, 62, 0], 2).await;
    let got = seen_until_ack(&mut ann, 2).await;
    assert!(got.contains(&Seen::BlockAck(2)), "{got:?}");
    assert_blocks(
        &ann,
        &[([2, 62, 0], state("air")), ([3, 63, 0], state("stone"))],
    );
    drop(ann);
    instance.shutdown().await;
    let after = files(&folder);
    let changed: Vec<_> = after
        .iter()
        .filter(|(p, b)| before.get(*p) != Some(b))
        .map(|(p, _)| p)
        .chain(before.keys().filter(|p| !after.contains_key(*p)))
        .collect();
    assert!(
        changed.is_empty(),
        "files of the world changed: {changed:?}"
    );

    let instance = start(&read_only, "stone").await;
    let ann = joined(&instance, "Ann").await;
    assert_blocks(
        &ann,
        &[([2, 62, 0], state("stone")), ([3, 63, 0], state("air"))],
    );
    instance.shutdown().await;
}

#[test]
fn an_upgrade_of_a_read_only_world_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let text = format!(
        "{}read-only = true\n",
        world("creative", 0.5, Some(dir.path()))
    );
    let config = orewyn::config::Config::from_toml(&text).unwrap();
    let why = orewyn::instance::upgrade_world(&config, "orewyn:world").unwrap_err();
    assert!(why.to_string().contains("read-only"), "{why}");
}
