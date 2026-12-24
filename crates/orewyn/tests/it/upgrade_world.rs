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

use std::time::Duration;

use orewyn::instance::{Instance, upgrade_world};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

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

/// The biome of every 4 blocks of the 5 by 5 chunks around `centre`, as a client gets them.
async fn biomes_around(world: &std::path::Path, centre: (i32, i32)) -> Vec<Option<u32>> {
    let spawn = [centre.0 * 16 + 8, 200, centre.1 * 16 + 8];
    let instance = Instance::start(&support::config_at(world, "", spawn))
        .await
        .expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let got = client.wait_for_chunks(25, Duration::from_mins(2)).await;
    assert!(got.unwrap(), "{:#?}", common::logs::lines());
    let row = |c: i32| ((c - 2) * 16..(c + 3) * 16).step_by(4);
    let mut out = Vec::new();
    for y in (-64..320).step_by(4) {
        for z in row(centre.1) {
            out.extend(row(centre.0).map(|x| client.biome_at(x, y, z)));
        }
    }
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn biomes_next_to_an_upgraded_world_reach_the_client_as_vanillas() {
    common::logs::capture();
    for reference in recordings::upgrades() {
        if !reference.join("blended").is_dir() {
            recordings::skip(&format!("{}: no blended chunks", reference.display()));
            continue;
        }
        let dir = tempfile::tempdir().unwrap();
        let (ours, theirs) = (dir.path().join("ours"), dir.path().join("theirs"));
        copy_tree(&reference.join("blend_input"), &ours);
        copy_tree(&reference.join("blended"), &theirs);
        // North of the old chunks, where old biomes reach into the new ones.
        let centre = (3, -8);
        let got = biomes_around(&ours, centre).await;
        let want = biomes_around(&theirs, centre).await;
        let wrong = got.iter().zip(&want).filter(|(a, b)| a != b).count();
        assert_eq!(wrong, 0, "{}", reference.display());
    }
}
