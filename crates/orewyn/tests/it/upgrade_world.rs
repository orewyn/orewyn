//! A world of an older version opens, and a client sees what it sees in vanilla's upgrade
//! of the same world. The worlds come from `cargo xtask reference-upgrades`; without them
//! the tests that need them say so and pass.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "tests fail loudly and say what they skip"
)]

use crate::common;
use crate::support;

use orewyn::instance::upgrade_world;

use crate::recordings;
use support::{config, copy_tree, differences, start, view};

#[tokio::test(flavor = "multi_thread")]
async fn a_client_sees_in_an_old_world_what_it_sees_in_vanillas_upgrade_of_it() {
    common::logs::capture();
    for reference in recordings::upgrades() {
        let dir = tempfile::tempdir().unwrap();
        let (ours, theirs) = (dir.path().join("ours"), dir.path().join("theirs"));
        copy_tree(&reference.join("input"), &ours);
        copy_tree(&reference.join("expected"), &theirs);
        let ours_view = view(&start(&ours).await).await;
        let their_view = view(&start(&theirs).await).await;
        let found = differences(&ours_view, &their_view, support::lush_caves());
        assert!(
            found.is_empty(),
            "{}: {found}\n{:#?}",
            reference.display(),
            common::logs::lines()
        );
        assert!(
            ours.join("upgrade-backup").is_dir(),
            "the originals are kept"
        );
    }
}

#[test]
fn upgrade_upgrades_every_chunk_keeps_the_backup_and_a_second_run_changes_nothing() {
    let Some(reference) = recordings::upgrades().into_iter().next() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    copy_tree(&reference.join("input"), &world);
    let first = upgrade_world(&config(&world, ""), "orewyn:world").unwrap();
    assert!(
        first.upgraded > 0 && first.upgraded == first.chunks,
        "{first:?}"
    );
    assert!(world.join("upgrade-backup").is_dir());
    let region = world.join("dimensions/minecraft/overworld/region/r.0.0.mca");
    let after = std::fs::read(&region).unwrap();
    let second = upgrade_world(&config(&world, ""), "orewyn:world").unwrap();
    assert_eq!(second.upgraded, 0);
    assert_eq!(second.chunks, first.chunks);
    assert_eq!(std::fs::read(&region).unwrap(), after);
}

#[test]
fn upgrade_without_the_backup_removes_it_when_the_world_is_done() {
    let Some(reference) = recordings::upgrades().into_iter().next() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    copy_tree(&reference.join("input"), &world);
    let config = config(&world, "keep-upgrade-backup = false\n");
    upgrade_world(&config, "orewyn:world").unwrap();
    assert!(!world.join("upgrade-backup").exists());
}

#[test]
fn a_world_older_than_1_18_is_refused_and_nothing_moves() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    orewyn::storage::anvil::WorldFolder::new(&world)
        .write_level_info(
            "old",
            7,
            (0, 64, 0),
            2730,
            &orewyn_shared::world::Preset::Normal,
        )
        .unwrap();
    std::fs::create_dir(world.join("region")).unwrap();
    let error = format!(
        "{:#}",
        upgrade_world(&config(&world, ""), "orewyn:world").unwrap_err()
    );
    assert!(
        error.contains("1.18") && error.contains("--forceUpgrade"),
        "{error}"
    );
    assert!(world.join("region").is_dir() && !world.join("upgrade-backup").exists());
}
