use std::path::Path;

use super::{FINGERPRINT, SOURCES, STAMP, check, record};

#[test]
fn data_is_refused_until_this_extraction_recorded_it() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let dir = dir.path();
    assert!(check(dir).is_ok(), "no extraction at all is not stale");
    std::fs::write(dir.join("version.json"), "{}").expect("write");
    let stale = check(dir).expect_err("data with no hash is stale");
    assert!(stale.to_string().contains("orewyn extract-data"));
    std::fs::write(dir.join(STAMP), "older\n").expect("write");
    assert!(check(dir).is_err());
    record(dir).expect("write");
    assert!(check(dir).is_ok());
}

#[test]
fn the_hash_covers_every_source_of_the_extraction() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let listed = |name: &str| SOURCES.iter().any(|(path, _)| path.ends_with(name));
    let extract = crates.join("orewyn-extract/src");
    for entry in std::fs::read_dir(&extract).expect("the extraction") {
        let name = entry.expect("an entry").file_name();
        let name = name.to_str().expect("a UTF-8 name");
        assert!(
            name == "NOTICE" || listed(&format!("orewyn-extract/src/{name}")),
            "add {name} to SOURCES"
        );
    }
    let light = std::fs::read_to_string(extract.join("light.rs")).expect("light.rs");
    for class in std::fs::read_dir(crates.join("orewyn/java")).expect("the Java sources") {
        let name = class.expect("an entry").file_name();
        let name = name.to_str().expect("a UTF-8 name");
        let class = name.trim_end_matches(".java");
        if light.contains(&format!("\"{class}\"")) {
            assert!(listed(name), "add {name} to SOURCES");
            assert!(
                light.contains(&format!("program!(\"{class}\")")),
                "carry {name}"
            );
        }
    }
}

/// A cache of CI is never overwritten, so data of an old extraction stays in it
/// until its name changes.
#[test]
fn the_name_of_the_data_cache_follows_the_extraction() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = std::process::Command::new("sh")
        .arg(".github/scripts/data-key.sh")
        .current_dir(root)
        .output()
        .expect("sh runs");
    let name = String::from_utf8(script.stdout).expect("UTF-8");
    let hash = &FINGERPRINT[..16];
    assert!(name.trim_end().ends_with(hash), "{name} lacks {hash}");
}
