use std::path::PathBuf;

use orewyn_datapack::{Content, Packs, VanillaFiles};
use orewyn_shared::world::BlockRegistry;

use super::sections::{BEHAVIOUR, COLLISION, LIGHT, PICKS, STATES};
use super::*;
use crate::instance::vanilla::files::{read_network, read_report};
use crate::vanilla::blocks::BlockTables;
use crate::vanilla::loot::{LootFiles, LootTables};
use crate::vanilla::reports::PickTable;
use crate::vanilla::worldgen::features::StateRegistry;

/// A data folder whose block report has air alone.
fn folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let version = dir.path().join(VERSION_NAME);
    std::fs::create_dir(&version).unwrap();
    std::fs::write(version.join("extraction.sha256"), "one\n").unwrap();
    dir
}

fn registry(block: &str) -> BlockRegistry {
    let report = format!(r#"{{"{block}":{{"states":[{{"id":0,"default":true}}]}}}}"#);
    BlockRegistry::from_report(&report).unwrap()
}

fn file(dir: &Path) -> PathBuf {
    dir.join(VERSION_NAME).join(FILE)
}

/// What [`keep`] gives when the report says `block`.
fn blocks(dir: &Path, block: &str) -> String {
    let table = keep(dir, &BLOCKS, || Ok(registry(block))).unwrap();
    table.block_names()[0].clone()
}

#[test]
fn the_second_read_takes_the_table_of_the_file() {
    let dir = folder();
    assert_eq!(blocks(dir.path(), "minecraft:air"), "minecraft:air");
    assert_eq!(blocks(dir.path(), "minecraft:stone"), "minecraft:air");
}

#[test]
fn a_file_that_does_not_fit_is_made_again() {
    let dir = folder();
    let identity = |version, extraction, code| Identity {
        version,
        extraction,
        code,
    };
    let stale = postcard::to_allocvec(&registry("minecraft:stale")).unwrap();
    for other in [
        identity("1.0", "one", CODE),
        identity(VERSION_NAME, "two", CODE),
        identity(VERSION_NAME, "one", "other code"),
    ] {
        let sections = [("blocks", stale.as_slice())];
        orewyn_prepared::write(&file(dir.path()), &other, &sections).unwrap();
        assert_eq!(blocks(dir.path(), "minecraft:air"), "minecraft:air");
        assert_eq!(blocks(dir.path(), "minecraft:stone"), "minecraft:air");
    }
}

#[test]
fn a_cut_or_altered_file_is_made_again() {
    let dir = folder();
    blocks(dir.path(), "minecraft:air");
    let whole = std::fs::read(file(dir.path())).unwrap();
    let mut altered = whole.clone();
    *altered.last_mut().unwrap() ^= 1;
    for damaged in [whole[..whole.len() - 1].to_vec(), altered, Vec::new()] {
        std::fs::write(file(dir.path()), damaged).unwrap();
        assert_eq!(blocks(dir.path(), "minecraft:stone"), "minecraft:stone");
        assert_eq!(blocks(dir.path(), "minecraft:air"), "minecraft:stone");
    }
}

#[test]
fn a_section_that_is_no_table_is_made_again() {
    let dir = folder();
    let identity = Identity {
        version: VERSION_NAME,
        extraction: "one",
        code: CODE,
    };
    let sections = [("other", &b"kept"[..]), ("blocks", &b"\xff"[..])];
    orewyn_prepared::write(&file(dir.path()), &identity, &sections).unwrap();
    assert_eq!(blocks(dir.path(), "minecraft:air"), "minecraft:air");
    let mut made = orewyn_prepared::read(&file(dir.path()), &identity).unwrap();
    assert_eq!(made.section("other").unwrap(), Some(b"kept".to_vec()));
}

#[test]
fn a_file_that_cannot_be_written_still_gives_the_table() {
    let dir = folder();
    // A folder in its place, which also stops the root user.
    std::fs::create_dir_all(file(dir.path()).join("held")).unwrap();
    assert_eq!(blocks(dir.path(), "minecraft:air"), "minecraft:air");
    assert_eq!(blocks(dir.path(), "minecraft:stone"), "minecraft:stone");
}

#[test]
fn instances_that_start_at_once_get_the_table_and_leave_one_whole_file() {
    let dir = folder();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| assert_eq!(blocks(dir.path(), "minecraft:air"), "minecraft:air"));
        }
    });
    assert_eq!(blocks(dir.path(), "minecraft:stone"), "minecraft:air");
    let version = dir.path().join(VERSION_NAME);
    assert_eq!(std::fs::read_dir(version).unwrap().count(), 2);
}

#[test]
fn the_table_of_the_file_equals_the_table_of_the_report() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let report = data.join(VERSION_NAME).join("reports/blocks.json");
    let text = std::fs::read_to_string(report).expect("run `cargo xtask extract-data`");
    let made = BlockRegistry::from_report(&text).unwrap();
    let bytes = postcard::to_allocvec(&made).unwrap();
    let kept: BlockRegistry = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(kept, made);
}

#[test]
fn the_block_tables_of_the_file_equal_those_of_the_reports() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let vanilla = data.join(VERSION_NAME);
    let read = || BlockTables::read(&vanilla).unwrap();
    let report = vanilla.join("reports/behaviour.json");
    let report = std::fs::read_to_string(report).unwrap();
    let picked = || PickTable::from_report(&report).unwrap();
    let dir = folder();
    keep(dir.path(), &BEHAVIOUR, || Ok(read().behaviour)).unwrap();
    keep(dir.path(), &LIGHT, || Ok(read().light)).unwrap();
    keep(dir.path(), &COLLISION, || Ok(read().collision)).unwrap();
    keep(dir.path(), &PICKS, || Ok(picked())).unwrap();
    // Each comes from the file: there is no report in its folder.
    let (kept, made) = (block_tables(dir.path()).unwrap(), read());
    assert_eq!(kept.behaviour, made.behaviour);
    assert_eq!(kept.light, made.light);
    assert_eq!(kept.collision, made.collision);
    assert_eq!(picks(dir.path()).unwrap(), picked());
}

#[test]
fn the_block_states_of_the_file_equal_those_of_the_reports() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let vanilla = data.join(VERSION_NAME);
    let made = StateRegistry::load(&vanilla).unwrap();
    let dir = folder();
    keep(dir.path(), &STATES, || Ok(StateRegistry::load(&vanilla)?)).unwrap();
    let kept = keep(dir.path(), &STATES, || {
        anyhow::bail!("the file has no block states")
    })
    .unwrap();
    assert!(kept == made, "the block states differ");
}

/// What `section` of the file gives, when nothing but the file can make it.
fn kept<T: Serialize + DeserializeOwned>(section: &Section<T>, made: T) -> T {
    let dir = folder();
    keep(dir.path(), section, || Ok(made)).unwrap();
    keep(dir.path(), section, || {
        anyhow::bail!("the file has no table")
    })
    .unwrap()
}

#[test]
fn the_registries_tags_and_recipes_of_the_file_equal_those_of_the_json_files() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let version = data.join(VERSION_NAME);
    let network = || read_network(&version).unwrap();
    let report = || read_report(&version).unwrap();
    assert_eq!(kept(&NETWORK, network()), network());
    assert_eq!(kept(&REPORT, report()), report());
    let read = || VanillaFiles::read(&version).unwrap();
    let files = kept(&CONTENT, read());
    assert_eq!(files, read());
    let packs = Packs::default();
    let (made, _) = Content::load_with(&version, &files, &packs, &|_, _| true, &[]).unwrap();
    let vanilla = Content::vanilla(&version).unwrap();
    assert!(!made.recipes.is_empty());
    assert_eq!(format!("{:?}", made.tags), format!("{:?}", vanilla.tags));
    assert_eq!(
        format!("{:?}", made.recipes),
        format!("{:?}", vanilla.recipes)
    );
}

#[test]
fn the_loot_tables_of_the_file_equal_those_of_the_json_files() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let version = data.join(VERSION_NAME);
    let read = || LootFiles::read(&version).unwrap();
    let files = kept(&LOOT, read());
    assert!(files == read(), "the loot files differ");
    let content = Content::vanilla(&version).unwrap();
    let built = |files| format!("{:?}", LootTables::from_files(files, &content).unwrap());
    assert!(built(files) == built(read()), "the loot tables differ");
}

/// What the sections that `orewyn` defines itself are read with.
const READ_BY_OREWYN: [&str; 2] = ["orewyn-behaviour", "orewyn-shared"];

#[test]
fn the_code_hash_covers_the_crate_of_each_section() {
    let covered: Vec<&str> = env!("OREWYN_CODE_CRATES").split(',').collect();
    let mut crates: Vec<String> = sections::types()
        .iter()
        .map(|table| table.split("::").next().unwrap().replace('_', "-"))
        .collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    while let Some(name) = crates.pop() {
        assert!(
            covered.contains(&name.as_str()),
            "build.rs covers no {name}"
        );
        // `orewyn` stands on every crate, most of which build no section.
        if name == "orewyn" {
            crates.extend(READ_BY_OREWYN.map(String::from));
            continue;
        }
        // What it stands on also decides what it builds.
        let manifest = std::fs::read_to_string(root.join(&name).join("Cargo.toml")).unwrap();
        let manifest: toml::Table = manifest.parse().unwrap();
        let used = manifest.get("dependencies").and_then(toml::Value::as_table);
        let used = used.into_iter().flat_map(|used| used.keys());
        crates.extend(used.filter(|name| name.starts_with("orewyn-")).cloned());
    }
}
