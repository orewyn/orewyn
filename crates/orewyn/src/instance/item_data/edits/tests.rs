//! The edits of plugins, on the recipes of the data.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use super::*;
use crate::instance::item_data::tests::{data, vanilla};
use crate::instance::item_data::{VERSION_NAME, files};

/// A shapeless recipe of one dirt whose result has these fields.
fn of_dirt(result: &str) -> String {
    format!(
        r#"{{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:dirt"],
            "result":{result}}}"#
    )
}

#[test]
fn a_bad_recipe_is_refused_and_changes_nothing() {
    let data = vanilla();
    let edits = data.edits.as_ref().unwrap();
    let diamond = r#"{"id":"minecraft:diamond"}"#;
    for id in ["no_space", "a:../b", "A:b", "a:", "a:b//c"] {
        assert!(edits.add("p", id, &of_dirt(diamond)).is_err(), "{id}");
    }
    let rich = r#"{"type":"minecraft:smelting","ingredient":"minecraft:dirt",
        "experience":1e30,"result":{"id":"minecraft:diamond"}}"#;
    let bad = [
        rich.to_owned(),
        of_dirt(r#"{"id":"minecraft:nothing"}"#),
        of_dirt(r#"{"id":"minecraft:diamond","count":65}"#),
        of_dirt(r#"{"id":"minecraft:diamond","components":1}"#),
        of_dirt(diamond).replace("minecraft:dirt", "#minecraft:../../../secret"),
        of_dirt(diamond).replace("minecraft:dirt", "#minecraft:no_such_tag"),
        of_dirt(diamond).replace("crafting_shapeless", "crafting_special_repairitem"),
        format!("{}{}", of_dirt(diamond), " ".repeat(MAX_JSON)),
    ];
    for json in bad {
        assert!(edits.add("p", "p:r", &json).is_err(), "{json:.200}");
    }
    assert!(edits.remove("p", "minecraft:no_such_recipe").is_err());
    assert!(edits.remove("p", "p:r").is_err());
    assert!(edits.take().is_none());
}

#[test]
fn edits_apply_once_and_leave_with_their_plugin() {
    let data = vanilla();
    let edits = data.edits.as_ref().unwrap();
    let dirt = data.table.get("minecraft:dirt").unwrap().id;
    let gives = |recipes: &Recipes| {
        let made = recipes.craft(&[Some(dirt)], 1)?;
        Some(made.kind.name.clone())
    };
    // A padded pattern is cut to its items.
    let shaped = r##"{"type":"minecraft:crafting_shaped","pattern":["   "," # ","   "],
        "key":{"#":"minecraft:dirt"},"result":{"id":"minecraft:emerald"}}"##;
    edits.add("a", "a:r", shaped).unwrap();
    let one = edits.take().unwrap();
    assert_eq!(gives(&one).as_deref(), Some("minecraft:emerald"));
    // The same edit again changes nothing.
    edits.add("a", "a:r", shaped).unwrap();
    assert!(edits.take().is_none());
    // Of two plugins with one ID, the one that sorts last wins.
    let diamond = of_dirt(r#"{"id":"minecraft:diamond"}"#);
    edits.add("b", "a:r", &diamond).unwrap();
    assert_eq!(
        gives(&edits.take().unwrap()).as_deref(),
        Some("minecraft:diamond")
    );
    edits.remove("b", "minecraft:oak_planks").unwrap();
    let without = edits.take().unwrap();
    assert!(without.book.id("minecraft:oak_planks").is_none());
    assert!(without.book.id("a:r").is_some());
    edits.forget("a");
    edits.forget("b");
    let vanilla = edits.take().unwrap();
    assert_eq!(gives(&vanilla), None);
    assert!(vanilla.book.id("minecraft:oak_planks").is_some());
    edits.forget("b");
    assert!(edits.take().is_none());
}

#[test]
fn a_plugins_edit_wins_over_a_pack() {
    let version = data().join(VERSION_NAME);
    let mut content = Content::vanilla(&version).unwrap();
    let json = serde_json::from_str(&of_dirt(r#"{"id":"minecraft:diamond"}"#)).unwrap();
    let packed = orewyn_datapack::Document { json, pack: true };
    content.recipes.insert("acme:gem".to_owned(), packed);
    let base = vanilla();
    let ids = crate::instance::vanilla::items(data()).unwrap();
    let stations = files::read(&version, &ids).unwrap().stations;
    let editor = Editor::new(true, stations, base.table.clone(), Arc::new(content));
    let gems = |recipes: &Recipes, item: &str| {
        let shapeless = recipes.shapeless.iter().chain(&recipes.added.shapeless);
        shapeless.filter(|r| r.result.kind.name == item).count()
    };
    let before = gems(&base.recipes, "minecraft:emerald");

    editor
        .add("p", "acme:gem", &of_dirt(r#"{"id":"minecraft:emerald"}"#))
        .unwrap();
    let edited = editor.take().unwrap();
    assert_eq!(gems(&edited, "minecraft:emerald"), before + 1);
    assert_eq!(
        gems(&edited, "minecraft:diamond"),
        gems(&base.recipes, "minecraft:diamond")
    );

    // A plugin removes a recipe of a pack too.
    editor.forget("p");
    editor.remove("p", "acme:gem").unwrap();
    let removed = editor.take().unwrap();
    assert_eq!(
        gems(&removed, "minecraft:diamond"),
        gems(&base.recipes, "minecraft:diamond")
    );
}

#[test]
fn turning_on_a_kind_reads_nothing_again_with_vanillas_recipes_on() {
    let data = vanilla();
    let edits = data.edits.as_ref().unwrap();
    assert!(edits.turn_on_vanilla("p", "crafting").is_ok());
    assert!(edits.turn_on_vanilla("p", "stonecutting").is_ok());
    let error = edits.turn_on_vanilla("p", "smelting").unwrap_err();
    assert!(error.contains("`crafting` or `stonecutting`"), "{error}");
    assert!(edits.take().is_none());
}

#[test]
fn a_recipe_that_lost_its_tag_in_a_reload_is_the_only_one_left_out() {
    let version = data().join(VERSION_NAME);
    let items = vanilla();
    let edits = items.edits.as_ref().unwrap();
    let with = crate::instance::data_packs::tagged_content(&version).unwrap();
    edits.reload(Arc::new(with));
    let gives = |item: &str| format!(r#"{{"id":"{item}"}}"#);
    let tagged = of_dirt(&gives("minecraft:emerald")).replace("minecraft:dirt", "#t:things");
    edits.add("p", "p:tagged", &tagged).unwrap();
    let plain = of_dirt(&gives("minecraft:diamond")).replace("minecraft:dirt", "minecraft:bedrock");
    edits.add("p", "p:plain", &plain).unwrap();
    let without = Content::vanilla(&version).unwrap();
    edits.reload(Arc::new(without));
    let recipes = edits.take().unwrap();
    let crafts = |item: &str| {
        let id = items.table.get(item).unwrap().id;
        let made = recipes.craft(&[Some(id)], 1)?;
        Some(made.kind.name.clone())
    };
    assert_eq!(
        crafts("minecraft:bedrock").as_deref(),
        Some("minecraft:diamond")
    );
    assert_eq!(crafts("minecraft:dirt"), None);
}
