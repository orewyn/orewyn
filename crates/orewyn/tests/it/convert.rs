//! `orewyn convert`: a world copied to another storage is what a client saw before.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::convert::{End, convert};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::config::Config;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use orewyn_shared::world::DimensionType;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
const ANVIL: &str = "vanilla:anvil";
const SLIME: &str = "slime:storage";
const POLAR: &str = "polar:storage";
const LINEAR: &str = "linear:storage";

fn config(storage: &str, path: &Path, generator: &str) -> Config {
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {DATA:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"{generator}\"\nstorage = \"{storage}\"\n\
         path = {:?}\n",
        path.display()
    );
    Config::from_toml(&text).expect("test config")
}

/// Runs the world with a flat generator of these blocks, and returns the blocks that a client
/// sees at the two layers that the generators fill.
async fn visit(storage: &str, path: &Path, flat: common::flat::Flat) -> [Option<u32>; 2] {
    let providers = WorldProviders::default().generator("test:flat", Arc::new(flat));
    let instance = Instance::start_full(
        &config(storage, path, "test:flat"),
        Vec::new(),
        None,
        &providers,
    )
    .await
    .expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let got = client
        .wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();
    assert!(got, "{:#?}", common::logs::lines());
    let seen = [client.block_at(5, -64, 5), client.block_at(5, 0, 5)];
    drop(client);
    instance.shutdown().await;
    seen
}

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
    let seen = visit(from.0, &source, common::flat::Flat { ..*flat }).await;
    let end = |storage: &str, path: &Path| End {
        storage: storage.to_owned(),
        path: path.display().to_string(),
    };
    let convert = |progress: &mut Vec<usize>| {
        convert(
            &config(from.0, &source, "test:flat"),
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
    assert_eq!(visit(to.0, &target, other).await, seen);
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
async fn anvil_to_linear() {
    round_trip((ANVIL, "from"), (LINEAR, "to")).await;
}

#[tokio::test]
async fn linear_to_anvil() {
    round_trip((LINEAR, "from"), (ANVIL, "to")).await;
}
