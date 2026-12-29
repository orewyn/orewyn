//! `orewyn compile`: the plugin cache is filled without a start
//! ([ADR-2781](../../../../../docs/adr/ADR-2781-a-command-fills-the-plugin-cache.md)).

use std::path::Path;
use std::process::{Command, Output};

use orewyn::instance::Instance;

use crate::common;
use common::plugins::{self, Dir, config_text};

use super::cache::{lines_for, motd_dir};

fn compile(dir: &Dir, work: &Path) -> Output {
    let config = work.join("orewyn.toml");
    std::fs::write(&config, config_text(dir, "")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .args(["compile", "--config"])
        .arg(&config)
        .current_dir(work)
        .output()
        .unwrap()
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// The cache of one place works in another, as after a copy of the directory to the machine
/// that runs the instance.
#[tokio::test]
async fn a_start_after_compile_compiles_nothing() {
    common::logs::capture();
    let work = tempfile::tempdir().unwrap();
    let built = work.path().join("built");
    let out = compile(&motd_dir(&built), work.path());
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8(out.stdout).unwrap();
    assert!(said.contains("package compiled and cached"), "{said}");
    assert!(
        said.contains("1 plugin packages are in the cache"),
        "{said}"
    );

    let copied = work.path().join("copied");
    copy(&built, &copied);
    let dir = motd_dir(&copied);
    let instance: Instance = plugins::start(&dir, "").await;
    instance.shutdown().await;
    assert_eq!(lines_for(&copied, "nothing compiled"), 1);
    assert_eq!(lines_for(&copied, "compiled and cached"), 0);
}

#[test]
fn compile_fails_without_a_cache() {
    let work = tempfile::tempdir().unwrap();
    let out = compile(&motd_dir(Path::new("")), work.path());
    assert!(!out.status.success(), "{out:?}");
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(said.contains("plugins.cache-dir"), "{said}");
}
