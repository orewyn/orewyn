//! How the tags and recipes of packs lie on those of vanilla.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn_datapack::{Content, Lists, Packs};

use super::{META, put};

fn tag(values: &str) -> String {
    format!(r#"{{"values": [{values}]}}"#)
}

fn items<'a>(content: &'a Content, name: &str) -> Vec<&'a str> {
    let members = content.tags.members("item", name).unwrap();
    members.iter().map(String::as_str).collect()
}

fn load(root: &Path) -> Content {
    let packs = Packs::open(&root.join("packs"), &Lists::default(), (129, 0));
    let known = |_: &str, id: &str| id != "minecraft:nothing";
    Content::load(&root.join("vanilla"), &packs, &known).unwrap()
}

#[test]
fn tags_add_up_replace_and_leave_broken_files_out() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let vanilla = "vanilla/data/minecraft";
    put(
        root,
        &format!("{vanilla}/tags/item/a.json"),
        &tag(r##""stone", "#b""##),
    );
    put(
        root,
        &format!("{vanilla}/tags/item/b.json"),
        &tag(r#""dirt""#),
    );
    put(
        root,
        &format!("{vanilla}/tags/item/c.json"),
        &tag(r#""sand""#),
    );
    put(root, &format!("{vanilla}/recipe/r.json"), "{}");
    put(root, &format!("{vanilla}/recipe/s.json"), "{}");
    put(root, "packs/p/pack.mcmeta", META);
    let data = "packs/p/data/minecraft";
    let more = tag(r#""sand", "dirt", {"id": "nothing", "required": false}"#);
    put(root, &format!("{data}/tags/item/b.json"), &more);
    let replaced = r#"{"replace": true, "values": ["gravel"]}"#;
    put(root, &format!("{data}/tags/item/c.json"), replaced);
    put(
        root,
        &format!("{data}/tags/item/a.json"),
        &tag(r#""nothing""#),
    );
    put(root, &format!("{data}/recipe/r.json"), "{");
    put(root, "packs/p/data/t/recipe/new.json", "{}");

    let content = load(root);
    // Nested tags stand in place, each member once.
    assert_eq!(
        items(&content, "a"),
        ["minecraft:stone", "minecraft:dirt", "minecraft:sand"]
    );
    assert_eq!(items(&content, "#minecraft:c"), ["minecraft:gravel"]);
    // What a broken file replaces does not come back.
    let ids: Vec<&str> = content.recipes.keys().map(String::as_str).collect();
    assert_eq!(ids, ["minecraft:s", "t:new"]);
    assert_ne!(content.tags.from_packs(), 0);
}

#[test]
fn hostile_tags_and_names_cost_neither_time_nor_the_start() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    put(
        root,
        "vanilla/data/minecraft/tags/item/kept.json",
        &tag(r#""stone""#),
    );
    put(
        root,
        "packs/p/pack.mcmeta",
        &META.replace(
            "}}",
            r#"}, "filter": {"block": [{"path": "tags/item/kept"}]}}"#,
        ),
    );
    let data = "packs/p/data/t/tags/item";
    // Looked into once each, or the 2^63 paths through them take for ever.
    for at in 0..63 {
        let next = format!(r##""#t:a{}""##, at + 1);
        put(
            root,
            &format!("{data}/a{at}.json"),
            &tag(&format!("{next}, {next}")),
        );
    }
    put(root, &format!("{data}/a63.json"), &tag(r#""dirt""#));
    put(root, &format!("{data}/Bad Name.json"), &tag(r#""dirt""#));

    let content = load(root);
    assert_eq!(items(&content, "t:a0"), ["minecraft:dirt"]);
    assert!(content.tags.members("item", "t:Bad Name").is_none());
    // A hidden tag of vanilla is there and empty.
    assert!(items(&content, "kept").is_empty());
}
