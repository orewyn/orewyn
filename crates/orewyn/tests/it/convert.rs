//! `orewyn convert`: a world copied to another storage is what a client saw before.

use crate::common;
use crate::common::flat::{config, visit};

mod slime_releases;

use std::path::Path;
use std::sync::Arc;

use orewyn::instance::convert::{End, convert};
use orewyn_shared::world::DimensionType;

const ANVIL: &str = "vanilla:anvil";
const SLIME: &str = "slime:storage";
const POLAR: &str = "polar:storage";
const LINEAR: &str = "linear:storage";

/// Saves a flat world with `from`, converts it to `to`, and checks that a client of the copy sees
/// the same blocks although its generator would give others.
async fn round_trip(from: (&str, &str), to: (&str, &str)) {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join(from.1);
    let target = dir.path().join(to.1);
    let flat = common::flat::flat();
    let other = common::flat::Flat {
        bedrock: flat.stone,
        stone: flat.bedrock,
        glowstone: flat.glowstone,
    };
    let seen = visit(from.0, &source, common::flat::flat()).await;
    let end = |storage: &str, path: &Path| End {
        storage: storage.to_owned(),
        path: path.display().to_string(),
    };
    let convert = |progress: &mut Vec<usize>| {
        convert(
            &config(from.0, &source),
            &end(from.0, &source),
            &end(to.0, &target),
            DimensionType::OVERWORLD,
            |p| progress.push(p.done),
        )
        .expect("converts")
    };
    let mut progress = Vec::new();
    let report = convert(&mut progress);
    assert!(report.written >= 25, "{report:?}");
    assert_eq!(report.skipped, 0);
    assert_eq!(progress.last(), Some(&report.written));
    // A second run finds every chunk there.
    let again = convert(&mut Vec::new());
    assert_eq!((again.written, again.skipped), (0, report.written));
    assert_eq!(visit(to.0, &target, Arc::new(other)).await, seen);
}

#[tokio::test]
async fn anvil_to_anvil() {
    round_trip((ANVIL, "from"), (ANVIL, "to")).await;
}

#[tokio::test]
async fn anvil_to_slime() {
    round_trip((ANVIL, "from"), (SLIME, "to.slime")).await;
}

#[tokio::test]
async fn slime_to_anvil() {
    round_trip((SLIME, "from.slime"), (ANVIL, "to")).await;
}

#[tokio::test]
async fn anvil_to_polar() {
    round_trip((ANVIL, "from"), (POLAR, "to.polar")).await;
}

#[tokio::test]
async fn polar_to_anvil() {
    round_trip((POLAR, "from.polar"), (ANVIL, "to")).await;
}

#[tokio::test]
async fn a_conversion_names_the_world_data_that_the_target_cannot_keep() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("from");
    visit(ANVIL, &source, common::flat::flat()).await;
    let end = |storage: &str, name: &str| End {
        storage: storage.to_owned(),
        path: dir.path().join(name).display().to_string(),
    };
    let lost = |to: &End| {
        let overworld = DimensionType::OVERWORLD;
        let from = end(ANVIL, "from");
        convert(&config(ANVIL, &source), &from, to, overworld, |_| {})
            .expect("converts")
            .unconverted
    };
    for to in [end(POLAR, "to.polar"), end(SLIME, "to.slime")] {
        let lost = lost(&to);
        assert!(lost.contains(&"seed"), "{lost:?}");
        assert!(lost.contains(&"spawn point"), "{lost:?}");
    }
    assert_eq!(lost(&end(LINEAR, "to")), Vec::<&str>::new());
}

#[tokio::test]
async fn anvil_to_linear() {
    round_trip((ANVIL, "from"), (LINEAR, "to")).await;
}

#[tokio::test]
async fn linear_to_anvil() {
    round_trip((LINEAR, "from"), (ANVIL, "to")).await;
}
