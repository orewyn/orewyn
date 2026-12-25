//! A test of a zipped data pack whose structure is turned.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::io::Write as _;
use std::path::Path;

use crate::block_based_tests::{block, pack, placed, press, run, starting, wired};
use crate::common::building::{state, state_of};
use crate::common::worlds::message;
use orewyn::storage::anvil::read_structure;
use orewyn::tools::testclient::protocol::generated::types::TestInstanceAction;

/// Zips the pack that [`pack`] wrote, and takes the folder away.
fn zip_pack(folder: &Path) {
    let root = folder.join("datapacks/tests");
    let file = std::fs::File::create(folder.join("datapacks/tests.zip")).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let mut folders = vec![root.clone()];
    while let Some(dir) = folders.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&root).unwrap().to_str().unwrap();
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file(name.replace('\\', "/"), options).unwrap();
            zip.write_all(&std::fs::read(&path).unwrap()).unwrap();
        }
    }
    zip.finish().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn a_test_of_a_zipped_pack_runs_turned_and_saves_unturned() {
    let (instance, mut ann, folder) = placed("block-turned", |f| {
        let mut structure = wired("accept", "");
        structure.blocks[3] = block([0, 0, 0], "oak_log", &[("axis", "x")]);
        pack(f, "turned", Some(&structure));
        let json = f.join("datapacks/tests/data/acme/test_instance/turned.json");
        let text = std::fs::read_to_string(&json).unwrap();
        let turned = text.replace(
            "\"max_ticks\"",
            "\"rotation\":\"clockwise_90\",\"max_ticks\"",
        );
        std::fs::write(json, turned).unwrap();
        zip_pack(f);
    })
    .await;
    let got = run(&mut ann, "acme:turned").await;
    let passed = message("[green]acme:turned passed! (0ms / 0gameticks)");
    assert_eq!(got, [starting("acme:turned"), passed]);
    // The row from west to east now runs from north to south, and its log with it.
    let start_block = state_of("test_block[mode=start]");
    assert_eq!(ann.block_at(1, 65, 3), start_block);
    assert_eq!(ann.block_at(1, 64, 5), state("stone"));
    assert_eq!(ann.block_at(1, 64, 3), state_of("oak_log[axis=z]"));

    let got = press(&mut ann, TestInstanceAction::Save, "acme:turned", [3, 2, 1]).await;
    assert_eq!(got, []);
    let saved = read_structure(&folder.join("generated/acme/structure/turned.nbt")).unwrap();
    assert_eq!(saved.size, [3, 2, 1]);
    let end = saved.blocks.iter().find(|b| b.pos == [2, 1, 0]).unwrap();
    assert_eq!(end.name, "minecraft:test_block");
    let log = saved.blocks.iter().find(|b| b.pos == [0, 0, 0]).unwrap();
    assert_eq!(log.properties, [("axis".to_owned(), "x".to_owned())]);
    instance.shutdown().await;
}
