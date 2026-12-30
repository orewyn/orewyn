//! The precompiled plugin cache
//! ([ADR-0065](../../../../docs/adr/ADR-0065-the-precompiled-plugin-cache.md)).

use crate::common;
use crate::common::clock;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use common::plugins::{self, Dir, pings, stage};
use orewyn::tools::testclient::TestClient;

static NEXT: AtomicU32 = AtomicU32::new(0);

fn cache_dir() -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("orewyn-cache-{}-{n}", std::process::id()))
}

pub(super) fn motd_dir(cache: &Path) -> Dir {
    stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:fields/motd", &["motd"], &[], "")],
    )])
    .cache(cache)
}

async fn motd_text(instance: &orewyn::instance::Instance) -> String {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.status().await.unwrap()["description"].to_string()
}

pub(super) fn lines_for(cache: &Path, what: &str) -> usize {
    let dir = cache.display().to_string();
    common::logs::lines()
        .iter()
        .filter(|l| l.contains(&dir) && l.contains(what))
        .count()
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(files(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// The log says what was compiled. Start times are not compared: compiling the test plugin takes
/// less than the noise of a loaded machine.
#[tokio::test]
async fn the_second_start_compiles_nothing() {
    common::logs::capture();
    let cache = cache_dir();
    let dir = motd_dir(&cache);
    let first = plugins::start(&dir, "").await;
    assert!(motd_text(&first).await.contains("from a plugin"));
    first.shutdown().await;
    assert_eq!(lines_for(&cache, "compiled and cached"), 1);
    assert!(
        !files(&cache).is_empty(),
        "the cache holds the machine code"
    );

    let second = plugins::start(&dir, "").await;
    assert!(motd_text(&second).await.contains("from a plugin"));
    second.shutdown().await;
    assert_eq!(
        lines_for(&cache, "nothing compiled"),
        1,
        "the second start reads the cache"
    );
    assert_eq!(lines_for(&cache, "compiled and cached"), 1);
    let _ = std::fs::remove_dir_all(&cache);
}

/// Wasmtime's cache worker writes a temporary file beside an entry after a hit, at any moment.
/// The log goes by what the cache answered, not by what the directory holds.
#[tokio::test]
async fn a_file_that_appears_in_the_cache_is_not_a_compilation() {
    common::logs::capture();
    let cache = cache_dir();
    let dir = motd_dir(&cache);
    plugins::start(&dir, "").await.shutdown().await;

    let compiled = cache.join("compiled");
    let stop = Arc::new(AtomicBool::new(false));
    let writer = std::thread::spawn({
        let stop = Arc::clone(&stop);
        move || {
            for n in 0..20_000 {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let name = format!("{n}.wip-atomic-write-stats");
                std::fs::write(compiled.join(name), b"stats").unwrap();
                clock::blocking::sleep(Duration::from_micros(100));
            }
        }
    });
    plugins::start(&dir, "").await.shutdown().await;
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();

    assert_eq!(lines_for(&cache, "nothing compiled"), 1);
    assert_eq!(lines_for(&cache, "compiled and cached"), 1);
    let _ = std::fs::remove_dir_all(&cache);
}

#[tokio::test]
async fn a_changed_package_is_compiled_again() {
    common::logs::capture();
    let cache = cache_dir();
    let dir = motd_dir(&cache);
    plugins::start(&dir, "").await.shutdown().await;
    let other = stage(&[(
        "orewyn_test_behaviors",
        &[pings(
            "test:fields/version",
            &["version-name", "protocol"],
            &[],
            "",
        )],
    )])
    .cache(&cache);
    let instance = plugins::start(&other, "").await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let s = client.status().await.unwrap();
    assert_eq!(s["version"]["name"], "Custom version text");
    instance.shutdown().await;
    assert_eq!(lines_for(&cache, "compiled and cached"), 2);
    assert_eq!(lines_for(&cache, "nothing compiled"), 0);
    let _ = std::fs::remove_dir_all(&cache);
}

/// Packages compile at the same time, and the log still says of each where its code came from.
#[tokio::test]
async fn the_log_says_which_package_of_a_start_was_compiled() {
    common::logs::capture();
    let cache = cache_dir();
    let two = |second: &str| {
        stage(&[
            (
                "orewyn_test_behaviors",
                &[pings("test:fields/motd", &["motd"], &[], "")],
            ),
            (
                "orewyn_test_behaviors",
                &[pings(second, &["version-name", "protocol"], &[], "")],
            ),
        ])
        .cache(&cache)
    };
    let dir = two("test:fields/version");
    plugins::start(&dir, "").await.shutdown().await;
    plugins::start(&dir, "").await.shutdown().await;
    assert_eq!(lines_for(&cache, "compiled and cached"), 2);
    assert_eq!(lines_for(&cache, "nothing compiled"), 2);
    let instance = plugins::start(&two("test:fields/other"), "").await;
    assert!(motd_text(&instance).await.contains("from a plugin"));
    instance.shutdown().await;
    assert_eq!(lines_for(&cache, "compiled and cached"), 3);
    assert_eq!(lines_for(&cache, "nothing compiled"), 3);
    let _ = std::fs::remove_dir_all(&cache);
}

#[tokio::test]
async fn a_corrupt_cache_entry_is_compiled_again() {
    common::logs::capture();
    let cache = cache_dir();
    let dir = motd_dir(&cache);
    plugins::start(&dir, "").await.shutdown().await;
    let stored = files(&cache);
    assert!(!stored.is_empty());
    for f in &stored {
        let _ = std::fs::write(f, b"this is not machine code");
    }
    let instance = plugins::start(&dir, "").await;
    assert!(motd_text(&instance).await.contains("from a plugin"));
    instance.shutdown().await;
    assert_eq!(lines_for(&cache, "nothing compiled"), 0);
    assert_eq!(lines_for(&cache, "compiled and cached"), 2);
    let _ = std::fs::remove_dir_all(&cache);
}

#[tokio::test]
async fn an_unwritable_cache_directory_warns_and_the_instance_starts() {
    common::logs::capture();
    let dir = motd_dir(Path::new("/dev/null/orewyn-cache"));
    let instance = plugins::start(&dir, "").await;
    assert!(motd_text(&instance).await.contains("from a plugin"));
    instance.shutdown().await;
    assert!(common::logs::has_line(&[
        "cannot be used",
        "/dev/null/orewyn-cache"
    ]));
}

/// The default config names the cache by a relative path, `cache/plugins`.
#[tokio::test]
async fn a_relative_cache_directory_is_used() {
    common::logs::capture();
    let cache = PathBuf::from(format!(
        "../../target/tmp/orewyn-cache-rel-{}",
        std::process::id()
    ));
    let dir = motd_dir(&cache);
    plugins::start(&dir, "").await.shutdown().await;
    plugins::start(&dir, "").await.shutdown().await;
    let cached = files(&cache);
    let _ = std::fs::remove_dir_all(&cache);
    assert!(!cached.is_empty(), "the cache holds the machine code");
}
