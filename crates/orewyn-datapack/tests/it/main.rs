//! The packs of a `datapacks` folder, as a reader sees them.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::io::Write as _;
use std::path::Path;

use orewyn_datapack::{Lists, Packs};

mod content;
mod index;

const META: &str = r#"{"pack": {"description": "a", "min_format": 129, "max_format": 129}}"#;
const FILE: &str = "data/acme/recipe/a.json";

fn put(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A pack `name` whose [`FILE`] says `name`.
fn pack(root: &Path, name: &str, meta: &str) {
    put(root, &format!("{name}/pack.mcmeta"), meta);
    put(root, &format!("{name}/{FILE}"), name);
}

fn lists(enabled: &[&str], disabled: &[&str]) -> Lists {
    let ids = |names: &[&str]| names.iter().map(|n| format!("file/{n}")).collect();
    Lists {
        enabled: ids(enabled),
        disabled: ids(disabled),
    }
}

/// What [`FILE`] says in each pack that is read, the lowest first.
fn read(packs: &Packs) -> Vec<String> {
    let mut read = Vec::new();
    packs.each(
        |f| f == FILE,
        64,
        |_, found| read.push(String::from_utf8(found.unwrap()).unwrap()),
    );
    read
}

#[test]
fn the_enabled_list_orders_the_disabled_one_drops_and_the_rest_follow_by_name() {
    let root = tempfile::tempdir().unwrap();
    for name in ["a", "b", "c", "d", "e"] {
        pack(root.path(), name, META);
    }
    let lists = lists(&["d", "b", "gone"], &["c"]);
    let packs = Packs::open(root.path(), &lists, (129, 0));
    assert_eq!(read(&packs), ["d", "b", "a", "e"]);
    assert_eq!(packs.find(FILE, 64).unwrap().unwrap(), b"e");
}

#[test]
fn a_pack_without_meta_or_with_a_feature_flag_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    put(root.path(), &format!("bare/{FILE}"), "bare");
    let flagged = r#"{"pack": {"description": "a"},
        "features": {"enabled": ["minecraft:trade_rebalance"]}}"#;
    pack(root.path(), "flagged", flagged);
    pack(root.path(), "broken", "{");
    pack(root.path(), "good", META);
    let packs = Packs::open(root.path(), &Lists::default(), (129, 0));
    assert_eq!(read(&packs), ["good"]);
}

#[test]
fn a_filter_hides_the_files_of_the_packs_below_and_of_vanilla() {
    let root = tempfile::tempdir().unwrap();
    pack(root.path(), "a", META);
    let filtering = r#"{"pack": {"description": "b"},
        "filter": {"block": [{"namespace": "ac", "path": "^recipe/"}]}}"#;
    put(root.path(), "b/pack.mcmeta", filtering);
    let packs = Packs::open(root.path(), &Lists::default(), (129, 0));
    assert!(packs.find(FILE, 64).is_none());
    assert!(read(&packs).is_empty());
    assert!(packs.hides(FILE));
    assert!(!packs.hides("data/acme/function/a.mcfunction"));
}

#[test]
fn the_last_overlay_for_the_format_wins() {
    let root = tempfile::tempdir().unwrap();
    let meta = r#"{"pack": {"description": "a"}, "overlays": {"entries": [
        {"directory": "one", "min_format": 129, "max_format": 130},
        {"directory": "two", "formats": [100, 129]},
        {"directory": "old", "min_format": 1, "max_format": [128, 5]}]}}"#;
    pack(root.path(), "a", meta);
    for overlay in ["one", "two", "old"] {
        put(root.path(), &format!("a/{overlay}/{FILE}"), overlay);
    }
    let packs = Packs::open(root.path(), &Lists::default(), (129, 0));
    assert_eq!(read(&packs), ["two"]);
    assert_eq!(packs.find(FILE, 64).unwrap().unwrap(), b"two");
}

#[test]
fn a_zip_is_read_as_a_folder_is() {
    let root = tempfile::tempdir().unwrap();
    let file = std::fs::File::create(root.path().join("z.zip")).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for (name, text) in [("pack.mcmeta", META), (FILE, "zipped")] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let packs = Packs::open(root.path(), &Lists::default(), (129, 0));
    assert_eq!(read(&packs), ["zipped"]);
}

/// A file over the limit is inflated that far, so it counts against the total (CWE-409).
#[test]
fn files_over_the_limit_use_up_the_total() {
    let root = tempfile::tempdir().unwrap();
    put(root.path(), "p/pack.mcmeta", META);
    let max = 1 << 20;
    let long = "#".repeat(max + 1);
    let most = orewyn_datapack::MAX_TOTAL / u64::try_from(max).unwrap();
    for i in 0..most {
        put(root.path(), &format!("p/data/t/function/a{i}"), &long);
    }
    put(root.path(), "p/data/t/function/z", "say z");
    let packs = Packs::open(root.path(), &Lists::default(), (129, 0));
    let mut read = 0;
    packs.each(
        |_| true,
        u64::try_from(max).unwrap(),
        |_, f| read += usize::from(f.is_ok()),
    );
    assert_eq!(read, 0);
}

/// As in vanilla, a filter that cannot be read hides nothing, and the pack stays.
#[test]
fn a_broken_filter_hides_nothing() {
    for block in [r#"["x"]"#, r#"[{"path": "("}]"#] {
        let root = tempfile::tempdir().unwrap();
        pack(root.path(), "a", META);
        let meta = format!(r#"{{"pack": {{"description": "b"}}, "filter": {{"block": {block}}}}}"#);
        pack(root.path(), "b", &meta);
        let packs = Packs::open(root.path(), &Lists::default(), (129, 0));
        assert_eq!(read(&packs), ["a", "b"], "{block}");
    }
}
