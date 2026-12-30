//! Writes that wait for their chunk when the world is exported or saved as a template.

use std::path::Path;

use orewyn::instance::{Instance, WorldProviders};

use super::{config, exported};
use crate::common;
use crate::common::clock::count_ticks;
use crate::common::plugins;
use crate::common::templates::{ANVIL, expect, make_template_seen, other};
use crate::common::worlds::join;

/// An instance whose plugin writes to an unloaded chunk of a new world as the first player
/// joins, with a template stored as far as `stored` chunks from its spawn point. `settings`
/// say what the world is made of and what takes the write.
async fn write_waiting(stored: u32, settings: &str) -> (Instance, plugins::Dir, tempfile::TempDir) {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let template = tmp.path().join(ANVIL.name);
    make_template_seen(ANVIL, &template, stored).await;
    let dir = plugins::package_of("orewyn_test_templates").settings("test:templates", settings);
    let config = config(&dir, ANVIL, &template, "");
    let providers = WorldProviders::default().generator("test:other", other());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    (instance, dir, tmp)
}

/// The template that was saved in the event that wrote the block, as a player sees it.
async fn save_waiting(stored: u32, made_of: &str, out: &str) {
    let _ = std::fs::remove_dir_all(out);
    let settings = format!("save-waiting = \"{out}/saved\", from = \"test:arena\"{made_of}");
    let (instance, _dir, _tmp) = write_waiting(stored, &settings).await;
    let (_ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    expect(&mut bob, [81, 70, 1], "minecraft:gold_block").await;
    instance.shutdown().await;
    std::fs::remove_dir_all(out).unwrap();
}

#[tokio::test]
async fn a_saved_template_holds_a_write_to_a_chunk_that_is_still_being_read() {
    Box::pin(save_waiting(6, "", "exports/test-templates-save-unread")).await;
}

#[tokio::test]
async fn a_saved_template_holds_a_write_that_waits_for_the_generator() {
    let made = ", generator = \"test:other\"";
    Box::pin(save_waiting(2, made, "exports/test-templates-save-unmade")).await;
}

#[tokio::test]
async fn an_export_holds_a_write_that_waits_for_the_generator() {
    let out = "exports/test-templates-export-unmade";
    let _ = std::fs::remove_dir_all(out);
    let file = Path::new(out).join("far.schem");
    let settings = format!(
        "save-waiting = \"\", generator = \"test:other\", export-file = {:?}",
        file.display()
    );
    let (instance, _dir, _tmp) = write_waiting(2, &settings).await;
    let (_ann, _) = join(&instance, "Ann").await;
    let schematic = exported(&file).await;
    assert_eq!(schematic.block(0, 0, 0), Some("minecraft:gold_block"));
    instance.shutdown().await;
    std::fs::remove_dir_all(out).unwrap();
}
