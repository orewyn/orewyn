//! The names under `minecraft:`, which plugins use to bring vanilla's advancements.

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
fn a_plugin_keeps_room_for_vanillas_tree_under_minecraft() {
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    let items = crate::instance::item_data::load_vanilla(&data_dir(), &ids).unwrap();
    let tags = orewyn_datapack::Content::vanilla(&data_dir().join(VERSION_NAME))
        .unwrap()
        .tags;
    let book = Book::new(Source::new(&tags).unwrap(), items).unwrap();
    for i in 0..4096 {
        book.add("test:one", &format!("minecraft:a{i}"), NOTHING)
            .unwrap();
    }
    let refused = book.add("test:one", "minecraft:more", NOTHING);
    assert!(refused.unwrap_err().contains("of `minecraft`"));
    // Its own names are counted apart, and so is each plugin.
    book.add("test:one", "test:more", NOTHING).unwrap();
    book.add("test:two", "minecraft:more", NOTHING).unwrap();
}

#[test]
fn an_advancement_that_lost_its_tag_in_a_reload_is_the_only_one_left_out() {
    let ids = crate::instance::vanilla::items(&data_dir()).unwrap();
    let items = crate::instance::item_data::load_vanilla(&data_dir(), &ids).unwrap();
    let version = data_dir().join(VERSION_NAME);
    let source = |content: &orewyn_datapack::Content| Source::new(&content.tags).unwrap();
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
    let load = || Source::new(&content.tags).unwrap();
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
