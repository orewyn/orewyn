//! The names of vanilla's advancements, which plugins take over when vanilla's are off.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::book::Book;
use crate::vanilla::progress::Error;
use crate::vanilla::progress::catalogue::{Files, Source};
use crate::version::VERSION_NAME;

const NOTHING: &str = r#"{"criteria":{"a":{"trigger":"minecraft:impossible"}}}"#;

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla")
}

fn read(version: &Path, tags: &orewyn_datapack::Tags) -> Result<Source, Error> {
    Source::new(Files::read(version)?, tags)
}

#[test]
fn a_plugin_keeps_as_many_of_vanillas_names_as_vanilla_has() {
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    let items = crate::instance::item_data::load_vanilla(&data_dir(), &ids).unwrap();
    let version = data_dir().join(VERSION_NAME);
    let content = orewyn_datapack::Content::vanilla(&version).unwrap();
    let load = || read(&version, &content.tags).unwrap();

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
        read(&version, &content.tags).unwrap().without_vanilla()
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

#[test]
fn what_the_packs_say_of_vanillas_names_holds_over_a_plugins() {
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    let items = crate::instance::item_data::load_vanilla(&data_dir(), &ids).unwrap();
    let version = data_dir().join(VERSION_NAME);
    let content = orewyn_datapack::Content::vanilla(&version).unwrap();
    let load = || read(&version, &content.tags).unwrap().without_vanilla();
    let book = Book::new(load(), Arc::clone(&items)).unwrap();
    let ids = |book: &Book| book.all().into_iter().map(|a| a.id).collect::<Vec<_>>();
    for id in ["minecraft:story/root", "minecraft:mine", "test:mine"] {
        book.add("test:one", id, NOTHING).unwrap();
    }

    // A reload adds a pack that hides one name and one that replaces another.
    let pack = serde_json::json!({"criteria":{"pack":{"trigger":"minecraft:impossible"}}});
    let changes = [
        ("minecraft:story/root".to_owned(), None),
        ("minecraft:mine".to_owned(), Some(pack.clone())),
        ("test:mine".to_owned(), Some(pack)),
    ];
    book.replace(super::packs::over(load(), &items, &changes.into()));
    let criteria = |id: &str| book.all().into_iter().find(|a| a.id == id);
    let criteria = |id: &str| criteria(id).map(|a| a.criteria);
    assert_eq!(ids(&book), ["minecraft:mine", "test:mine"]);
    assert_eq!(criteria("minecraft:mine").unwrap(), ["pack"]);
    // Outside vanilla's names the plugin's still wins.
    assert_eq!(criteria("test:mine").unwrap(), ["a"]);

    // A reload that takes the pack away gives the plugin's back.
    book.replace(load());
    assert_eq!(
        ids(&book),
        ["minecraft:mine", "minecraft:story/root", "test:mine"]
    );
}
