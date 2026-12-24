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
    for file in ["honeycomb.json", "axe.json"] {
        let Some(transforms) = transforms(file) else {
            return;
        };
        for transform in &transforms {
            let change = match transform["particle"].as_str() {
                Some("wax_on") => Change::Wax,
                Some("scrape") => Change::Scrape,
                Some("wax_off") => Change::Unwax,
                None => Change::Strip,
                other => panic!("{file}: {other:?}"),
            };
            let sound = format!("minecraft:{}", change.sound());
            assert_eq!(transform["sound"], sound.as_str());
            let rules = &transform["block_state_provider"]["rules"];
            for rule in rules.as_array().expect("a list of rules") {
                let from = rule["if_true"]["blocks"].as_str().expect("one block");
                let to = &rule["then"]["source"]["id"];
                let ours = change.named(from);
                assert_eq!(ours.as_deref(), to.as_str(), "{file}: {from}");
                checked += 1;
            }
        }
    }
    // Fifteen kinds of copper at four stages: waxed and unwaxed, and three scraped. And 25
    // kinds of wood stripped.
    assert_eq!(checked, 15 * (4 + 4 + 3) + 25);
}
