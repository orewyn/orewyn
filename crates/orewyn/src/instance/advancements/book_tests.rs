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

#[test]
fn an_advancement_that_lost_its_tag_in_a_reload_is_the_only_one_left_out() {
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    let items = crate::instance::item_data::load_vanilla(&data_dir(), &ids).unwrap();
    let version = data_dir().join(VERSION_NAME);
    let source = |content: &orewyn_datapack::Content| {
        Source::load(&version, &content.tags)
            .unwrap()
            .without_vanilla()
    };
    let with = crate::instance::data_packs::tagged_content(&version).unwrap();
    let book = Book::new(source(&with), items).unwrap();
    let tagged = r##"{"criteria":{"a":{"trigger":"minecraft:inventory_changed",
        "conditions":{"items":[{"items":"#t:things"}]}}}}"##;
    book.add("test:one", "test:tagged", tagged).unwrap();
    book.add("test:one", "test:plain", NOTHING).unwrap();
    let ids = |book: &Book| book.all().into_iter().map(|a| a.id).collect::<Vec<_>>();
    assert_eq!(ids(&book), ["test:plain", "test:tagged"]);
    let without = orewyn_datapack::Content::vanilla(&version).unwrap();
    book.replace(source(&without));
    assert_eq!(ids(&book), ["test:plain"]);
}
