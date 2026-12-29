//! The `orewyn:data` section of a package.

use orewyn_contracts::{
    DataFiles, MAX_DATA, MAX_DATA_FILES, files_from_section, manifests_from_wasm, wasm_with_data,
    wasm_with_manifests,
};
use serde_json::json;

#[test]
fn a_data_section_keeps_its_limits() {
    let long = files_from_section(&vec![b' '; MAX_DATA + 1]).unwrap_err();
    assert!(long.to_string().contains("bytes"), "{long}");
    let many: DataFiles = (0..=MAX_DATA_FILES)
        .map(|n| (format!("data/a/instrument/{n}.json"), json!({})))
        .collect();
    let many = wasm_with_data(b"\0asm\x01\0\0\0", &many).unwrap_err();
    assert!(many.to_string().contains("files"), "{many}");
}

#[test]
fn a_package_has_one_data_section() {
    let text = "id = \"a:b\"\nversion = \"1.0.0\"\n";
    let files: DataFiles = [("data/a/instrument/c.json".to_owned(), json!({}))].into();
    let package = wasm_with_manifests(b"\0asm\x01\0\0\0", text);
    let once = wasm_with_data(&package, &files).unwrap();
    assert_eq!(manifests_from_wasm(&once).unwrap()[0].data, files);
    let twice = wasm_with_data(&once, &files).unwrap();
    assert!(manifests_from_wasm(&twice).is_err());
}
