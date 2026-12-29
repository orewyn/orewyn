//! Every entry of vanilla's, of the registries that can be added to, passes the checks.

use std::path::Path;

use orewyn_registry::{Candidate, Known, REGISTRIES, load};
use serde_json::Value;

struct All;

impl Known for All {
    fn entry(&self, _: &str, id: &str) -> bool {
        // The entries are added under the namespace `copy`, so they replace nothing.
        !id.starts_with("copy:")
    }

    fn tag(&self, _: &str, _: &str) -> bool {
        true
    }

    fn property(&self, _: &str, _: &str, _: &str) -> bool {
        true
    }
}

fn files(dir: &Path, prefix: &str, out: &mut Vec<(String, Value)>) {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    for path in paths {
        let name = path.file_stem().unwrap().to_string_lossy();
        if path.is_dir() {
            files(&path, &format!("{prefix}{name}/"), out);
        } else {
            let text = std::fs::read(&path).unwrap();
            let json = serde_json::from_slice(&text).unwrap();
            out.push((format!("{prefix}{name}"), json));
        }
    }
}

#[test]
fn vanilla_entries_pass_the_checks() {
    let data =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1/data/minecraft");
    let mut candidates = Vec::new();
    for registry in REGISTRIES {
        let mut found = Vec::new();
        files(&data.join(registry), "", &mut found);
        assert!(!found.is_empty(), "{registry}");
        candidates.extend(found.into_iter().map(|(name, json)| Candidate {
            registry: registry.to_owned(),
            id: format!("copy:{name}"),
            json: Ok(json),
        }));
    }
    let all = candidates.len();
    let added = load(candidates, &All);
    let refused: Vec<_> = added
        .refused
        .iter()
        .map(|r| format!("{} {}: {}", r.registry, r.id, r.why))
        .collect();
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    assert_eq!(added.entries.values().map(Vec::len).sum::<usize>(), all);
}
