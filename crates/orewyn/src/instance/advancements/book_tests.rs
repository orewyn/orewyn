//! The names of vanilla's advancements, which plugins take over when vanilla's are off.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::PathBuf;
use std::sync::Arc;

use super::book::Book;
use crate::vanilla::progress::catalogue::Source;
use crate::version::VERSION_NAME;

const NOTHING: &str = r#"{"criteria":{"a":{"trigger":"minecraft:impossible"}}}"#;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla")
}

#[test]
fn a_plugin_keeps_as_many_of_vanillas_names_as_vanilla_has() {
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    let items = crate::instance::item_data::load_vanilla(&data_dir(), &ids).unwrap();
    let version = data_dir().join(VERSION_NAME);
    let content = orewyn_datapack::Content::vanilla(&version).unwrap();
    let load = || Source::load(&version, &content.tags).unwrap();

    let on = Book::new(load(), Arc::clone(&items)).unwrap();
    let refused = on.add("test:one", "minecraft:story/root", NOTHING);
    assert!(refused.unwrap_err().contains("vanilla's"));

    let source = load().without_vanilla();
    let most = source.dropped();
    let off = Book::new(source, items).unwrap();
    for i in 0..most {
        off.add("test:one", &format!("minecraft:a{i}"), NOTHING)
            .unwrap();
    }
    let refused = off.add("test:one", "minecraft:more", NOTHING);
    assert!(refused.unwrap_err().contains("of `minecraft`"));
    // Its own names are counted apart, and so is each plugin.
    off.add("test:one", "test:more", NOTHING).unwrap();
    off.add("test:two", "minecraft:more", NOTHING).unwrap();
}
