//! Backups: a restored backup shows the blocks as they were when it was made, a schedule
//! keeps only the newest ones ([ADR-0452]), and the saved worlds and the database of plugins
//! are in it too ([ADR-0454]).

mod single_worlds;
mod slow_saves;

use crate::common::clock;
use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, restore_backup};
use orewyn::storage::backup;

use crate::common;
use crate::plugins::database::visit;
use crate::saved_worlds;
use common::answers::seen_until;
use common::building::{joined, start, world};
use common::logs;
use common::plugins;
use common::scene;
use common::templates::expect;
use common::worlds::{join, seen};
use orewyn::tools::testclient::Seen;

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
pub(crate) async fn answers(instance: &Instance, line: &str, answer: &str) {
    let from = logs::lines().len();
    instance.command(line);
    waits_for(from, answer).await;
}

async fn waits_for(from: usize, answer: &str) {
    for _ in 0..600 {
        if logs::has_line_since(from, &[answer]) {
            return;
        }
        clock::sleep(Duration::from_millis(100)).await;
    }
    panic!("nothing said `{answer}`: {:#?}", logs::lines());
}

#[tokio::test]
async fn a_restored_backup_holds_the_blocks_of_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let text = config(dir.path(), "");
    // The test reads the log, which `scene::start` does not capture.
    logs::capture();
    let instance = scene::start(&text, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    answers(&instance, "backup list", "There are no backups").await;
    scene::block(&instance, [1, 70, 1], "gold_block");
    expect(&mut ann, [1, 70, 1], "minecraft:gold_block").await;
    answers(&instance, "backup", "Made the backup ").await;
    scene::block(&instance, [1, 70, 1], "diamond_block");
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
async fn a_restored_backup_puts_a_player_where_it_was_at_the_backup() {
    let dir = tempfile::tempdir().unwrap();
    let text = config(dir.path(), "");
    let instance = start(&text, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    seen(&mut ann, 300).await;
    answers(&instance, "backup", "Made the backup ").await;
    ann.move_to(6.5, 63.0, 0.5).await.unwrap();
    seen(&mut ann, 300).await;
    instance.shutdown().await;

    restore_only(dir.path(), &text);
    assert!(!dir.path().join("world/orewyn-snapshot").exists());

    let instance = start(&text, "stone").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let back =
        |s: &Seen| matches!(s, Seen::Teleport { position, .. } if *position == (3.5, 63.0, 0.5));
    let got = seen_until(&mut ann, |got| got.iter().any(back)).await;
    assert!(got.iter().any(back), "{got:?}");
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
        clock::sleep(Duration::from_millis(100)).await;
    }
    instance.shutdown().await;
    assert!(made.len() >= 4, "{made:?}: {:#?}", logs::lines());
    let kept = backup::list(&backups).unwrap();
    assert!((1..=2).contains(&kept.len()), "{kept:?}");
    assert!(!kept.contains(&made[0]), "{kept:?}");
}

/// The `[backup]` table for a folder in `dir`.
pub(crate) fn folder(dir: &Path) -> String {
    let folder = dir.join("backups");
    format!("[backup]\nfolder = {:?}\n", folder.display().to_string())
}

/// Restores the only backup of `dir` into what the config `text` says.
pub(crate) fn restore_only(dir: &Path, text: &str) {
    let names = backup::list(&dir.join("backups")).unwrap();
    assert_eq!(names.len(), 1, "{names:?}");
    restore_backup(&Config::from_toml(text).unwrap(), &names[0]).unwrap();
}

#[tokio::test]
async fn a_restored_backup_holds_the_saved_worlds_of_plugins() {
    let dir = tempfile::tempdir().unwrap();
    logs::capture();
    let plugin = plugins::package_of("orewyn_test_saved_worlds");
    let lists = common::lists::Lists::new("backup-saved");
    let text = format!(
        "{}{}[worlds]\nview-distance = 2\nsaved-folder = {:?}\n[worlds.\"orewyn:lobby\"]\n",
        lists.toml(),
        folder(dir.path()),
        dir.path().join("saved").display().to_string()
    );
    let instance = plugins::start(&plugin, &text).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    saved_worlds::run(&mut ann, "sw create test:a", "done").await;
    saved_worlds::write_gold(&mut ann, "test:a", 1).await;
    answers(&instance, "backup", "Made the backup ").await;
    saved_worlds::write_gold(&mut ann, "test:a", 2).await;
    // An unload right after a backup was asked for waits for the copy and loses nothing.
    saved_worlds::run(&mut ann, "sw go orewyn:lobby", "done").await;
    instance.command("backup");
    saved_worlds::run(&mut ann, "sw unload test:a", "done").await;
    saved_worlds::run(&mut ann, "sw load test:a", "done").await;
    saved_worlds::run(&mut ann, "sw go test:a", "done").await;
    expect(&mut ann, [2, 70, 1], "minecraft:gold_block").await;
    instance.shutdown().await;

    let backups = dir.path().join("backups");
    let names = backup::list(&backups).unwrap();
    restore_backup(&Config::from_toml(&text).unwrap(), &names[0]).unwrap();

    let instance = plugins::start(&plugin, &text).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    saved_worlds::run(&mut ann, "sw load test:a", "done").await;
    saved_worlds::run(&mut ann, "sw go test:a", "done").await;
    expect(&mut ann, [1, 70, 1], "minecraft:gold_block").await;
    expect(&mut ann, [2, 70, 1], "minecraft:air").await;
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restored_backup_holds_the_database_of_the_plugins() {
    let dir = tempfile::tempdir().unwrap();
    logs::capture();
    let plugin = plugins::package_of("orewyn_test_database");
    // Without a world table, the restore would lock `worlds/world`, which other tests share.
    let text = format!(
        "{}[database]\nurl = \"sqlite:{}\"\n[worlds.\"orewyn:world\"]\n",
        folder(dir.path()),
        dir.path().join("plugins.db").display()
    );
    let instance = plugins::start(&plugin, &text).await;
    visit(&instance, "Ann", "visit 1").await;
    answers(&instance, "backup", "Made the backup ").await;
    visit(&instance, "Bob", "visit 2").await;
    instance.shutdown().await;

    restore_only(dir.path(), &text);

    let instance = plugins::start(&plugin, &text).await;
    visit(&instance, "Cat", "visit 2").await;
    instance.shutdown().await;
}
