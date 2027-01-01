//! The names that the changes work out are those of vanilla's rules.

use std::path::Path;

use serde_json::Value;

use super::Change;

/// The rules of one `block_transformer` file, or none without the extracted data.
fn transforms(file: &str) -> Option<Vec<Value>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let path = dir.join("data/minecraft/block_transformer").join(file);
    let Ok(text) = std::fs::read_to_string(path) else {
        eprintln!("data/vanilla/26.4.1 has no {file}: run `cargo xtask extract-data`");
        return None;
    };
    serde_json::from_str(&text).expect("the file is JSON")
}

#[test]
fn every_rule_of_vanilla_for_names_holds() {
    let mut checked = 0;
    let Some(transforms) = transforms("axe.json") else {
        return;
    };
    // The rules with particles scrape and unwax copper, which a plugin does.
    for transform in transforms.iter().filter(|t| t["particle"].is_null()) {
        let sound = format!("minecraft:{}", Change::Strip.sound());
        assert_eq!(transform["sound"], sound.as_str());
        let rules = &transform["block_state_provider"]["rules"];
        for rule in rules.as_array().expect("a list of rules") {
            let from = rule["if_true"]["blocks"].as_str().expect("one block");
            let to = &rule["then"]["source"]["id"];
            let ours = Change::Strip.named(from);
            assert_eq!(ours.as_deref(), to.as_str(), "{from}");
            checked += 1;
        }
    }
    // The kinds of wood.
    assert_eq!(checked, 25);
}
