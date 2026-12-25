//! Backups: a restored backup shows the blocks as they were when it was made, and a schedule
//! keeps only the newest ones ([ADR i1052]).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, restore_backup};
use orewyn::storage::backup;

use crate::common;
use common::building::{joined, start, world};
use common::logs;
use common::templates::expect;

/// The flat test world in `dir`, backed up beside it.
fn config(dir: &Path, rest: &str) -> String {
    let folder = dir.join("backups");
    let world = world("creative", 0.5, Some(&dir.join("world")));
    format!(
        "{world}[backup]\nfolder = {:?}\n{rest}",
        folder.display().to_string()
    )
}

/// Runs a console line and waits for a later line of the log with `answer` in it.
async fn answers(instance: &Instance, line: &str, answer: &str) {
    let from = logs::lines().len();
    instance.command(line);
    waits_for(from, answer).await;
}

async fn waits_for(from: usize, answer: &str) {
    for _ in 0..600 {
        if logs::has_line_since(from, &[answer]) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("nothing said `{answer}`: {:#?}", logs::lines());
}

#[tokio::test]
async fn a_restored_backup_holds_the_blocks_of_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let text = config(dir.path(), "");
    let instance = start(&text, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    answers(&instance, "backup list", "There are no backups").await;
    instance.command("setblock 1 70 1 gold_block");
    expect(&mut ann, [1, 70, 1], "minecraft:gold_block").await;
    answers(&instance, "backup", "Made the backup ").await;
    instance.command("setblock 1 70 1 diamond_block");
    expect(&mut ann, [1, 70, 1], "minecraft:diamond_block").await;
    answers(&instance, "backup list", "Backups: ").await;
    instance.shutdown().await;

    let names = backup::list(&dir.path().join("backups")).unwrap();
    let parsed = Config::from_toml(&text).unwrap();
    let done = restore_backup(&parsed, &names[0]).unwrap();
    assert!(
        done[0]
            .previous
            .as_ref()
            .unwrap()
            .join("level.dat")
            .is_file()
    );

    let instance = start(&text, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    expect(&mut ann, [1, 70, 1], "minecraft:gold_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_schedule_backs_up_and_keeps_the_newest() {
    let dir = tempfile::tempdir().unwrap();
    let instance = start(&config(dir.path(), "interval = 20\nkeep = 2\n"), "stone").await;
    let mut made = Vec::new();
    let backups = dir.path().join("backups");
    for _ in 0..600 {
        for name in backup::list(&backups).unwrap() {
            if !made.contains(&name) {
                made.push(name);
            }
        }
        if made.len() >= 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    instance.shutdown().await;
    assert!(made.len() >= 4, "{made:?}: {:#?}", logs::lines());
    let kept = backup::list(&backups).unwrap();
    assert!((1..=2).contains(&kept.len()), "{kept:?}");
    assert!(!kept.contains(&made[0]), "{kept:?}");
}
