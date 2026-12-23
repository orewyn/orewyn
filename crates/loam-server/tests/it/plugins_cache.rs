//! The precompiled plugin cache
//! ([ADR 0082](../../../../docs/adr/0082-the-precompiled-plugin-cache.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use common::plugins::{self, Dir, pings, stage};
use loam_testclient::TestClient;

static NEXT: AtomicU32 = AtomicU32::new(0);

fn cache_dir() -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("loam-cache-{}-{n}", std::process::id()))
}

fn motd_dir(cache: &Path) -> Dir {
    stage(&[(
        "loam_test_behaviors",
        &[pings("test:fields/motd", &["motd"], &[], "")],
    )])
    .cache(cache)
}

async fn motd_text(instance: &loam_server::Instance) -> String {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.status().await.unwrap()["description"].to_string()
}

fn lines_for(cache: &Path, what: &str) -> usize {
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

#[tokio::test]
async fn the_second_start_compiles_nothing_and_is_faster() {
    common::logs::capture();
    let cache = cache_dir();
    let dir = motd_dir(&cache);
    let t = Instant::now();
    let first = plugins::start(&dir, "").await;
    let cold = t.elapsed();
    assert!(motd_text(&first).await.contains("from a plugin"));
    first.shutdown().await;
    assert_eq!(lines_for(&cache, "compiled and cached"), 1);
    assert!(
        !files(&cache).is_empty(),
        "the cache holds the machine code"
    );

    let t = Instant::now();
    let second = plugins::start(&dir, "").await;
    let warm = t.elapsed();
    assert!(motd_text(&second).await.contains("from a plugin"));
    second.shutdown().await;
    assert_eq!(
        lines_for(&cache, "nothing compiled"),
        1,
        "the second start reads the cache"
    );
    assert_eq!(lines_for(&cache, "compiled and cached"), 1);
    assert!(warm < cold, "warm {warm:?} should be under cold {cold:?}");
    let _ = std::fs::remove_dir_all(&cache);
}

#[tokio::test]
async fn a_changed_package_is_compiled_again() {
    common::logs::capture();
    let cache = cache_dir();
    let dir = motd_dir(&cache);
    plugins::start(&dir, "").await.shutdown().await;
    let other = stage(&[(
        "loam_test_behaviors",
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
    let dir = motd_dir(Path::new("/dev/null/loam-cache"));
    let instance = plugins::start(&dir, "").await;
    assert!(motd_text(&instance).await.contains("from a plugin"));
    instance.shutdown().await;
    assert!(common::logs::has_line(&[
        "cannot be written",
        "/dev/null/loam-cache"
    ]));
}

/// The default config names the cache by a relative path, `cache/plugins`.
#[tokio::test]
async fn a_relative_cache_directory_is_used() {
    common::logs::capture();
    let cache = PathBuf::from(format!(
        "../../target/tmp/loam-cache-rel-{}",
        std::process::id()
    ));
    let dir = motd_dir(&cache);
    plugins::start(&dir, "").await.shutdown().await;
    plugins::start(&dir, "").await.shutdown().await;
    let cached = files(&cache);
    let _ = std::fs::remove_dir_all(&cache);
    assert!(!cached.is_empty(), "the cache holds the machine code");
}
