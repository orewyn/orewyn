//! The files of packs by path: listed, counted and read from one pack.

use orewyn_datapack::{Lists, Packs};

use super::{FILE, META, pack, put};

fn open(root: &std::path::Path) -> Packs {
    Packs::open(root, &Lists::default(), (129, 0))
}

fn copy(packs: &Packs, path: &str, at: usize) -> Option<Result<String, String>> {
    let found = packs.read_copy(path, at, 64)?;
    Some(
        found
            .map(|b| String::from_utf8(b).unwrap())
            .map_err(|e| e.to_string()),
    )
}

#[test]
fn each_pack_gives_its_copy_and_a_filter_hides_those_below() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    pack(root, "a", META);
    pack(root, "b", META);
    put(root, "a/data/acme/dialog/gone.json", "x");
    let filter = r#"{"pack": {"description": "c", "min_format": 129, "max_format": 129},
        "filter": {"block": [{"path": "dialog/gone"}]}}"#;
    put(root, "c/pack.mcmeta", filter);
    let packs = open(root);
    assert_eq!(packs.list(""), ["data/"]);
    assert_eq!(packs.list("data/acme"), ["recipe/"]);
    assert_eq!(packs.list("data/acme/recipe/"), ["a.json"]);
    assert_eq!(packs.list("data/none"), Vec::<String>::new());
    assert_eq!(packs.copies(FILE), 2);
    assert_eq!(copy(&packs, FILE, 0), Some(Ok("a".to_owned())));
    assert_eq!(copy(&packs, FILE, 1), Some(Ok("b".to_owned())));
    assert_eq!(copy(&packs, FILE, 2), None);
    assert_eq!(packs.copies("data/acme/dialog/gone.json"), 0);
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_its_pack_is_not_followed() {
    let root = tempfile::tempdir().unwrap();
    let outside = root.path().join("secret");
    std::fs::write(&outside, "secret").unwrap();
    let folder = root.path().join("packs");
    pack(&folder, "a", META);
    let link = folder.join("a/data/acme/recipe/link.json");
    std::os::unix::fs::symlink(outside, link).unwrap();
    let read = copy(&open(&folder), "data/acme/recipe/link.json", 0);
    assert_eq!(read, Some(Err("a link that leaves its pack".to_owned())));
}

#[test]
fn a_dialog_holds_the_dialogs_of_the_packs_that_it_names() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    pack(root, "a", META);
    let list = r##"{"type": "minecraft:dialog_list", "title": "L",
        "dialogs": ["acme:one", "quick_actions", "#minecraft:pause_screen_additions"]}"##;
    put(root, "a/data/acme/dialog/list.json", list);
    let one = r#"{"type": "minecraft:notice", "title": "One"}"#;
    put(root, "a/data/acme/dialog/one.json", one);
    let astray = r#"{"type": "dialog_list", "title": "L", "dialogs": "acme:none"}"#;
    put(root, "a/data/acme/dialog/lost.json", astray);
    let packs = open(root);
    let known = |name: &str| name.starts_with('#') || name == "minecraft:quick_actions";

    let held = packs.dialog("acme:list", &known).unwrap().unwrap();
    assert_eq!(held["dialogs"][0]["title"], "One");
    assert_eq!(held["dialogs"][1], "quick_actions");
    assert_eq!(held["dialogs"][2], "#minecraft:pause_screen_additions");
    let why = packs.dialog("acme:lost", &known).unwrap().unwrap_err();
    assert_eq!(why, "there is no dialog `acme:none`");
    assert!(packs.dialog("acme:none", &known).is_none());
}
