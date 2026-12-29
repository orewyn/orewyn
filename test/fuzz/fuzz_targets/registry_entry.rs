//! The registry entries of data packs and plugins: any JSON is checked and left out or sent,
//! never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn_registry::{Candidate, Known, REGISTRIES, load};

struct Anything;

impl Known for Anything {
    fn entry(&self, _: &str, id: &str) -> bool {
        !id.starts_with("t:")
    }

    fn tag(&self, _: &str, _: &str) -> bool {
        true
    }

    fn property(&self, _: &str, _: &str, _: &str) -> bool {
        true
    }
}

fuzz_target!(|text: &str| {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let candidates = REGISTRIES.map(|registry| Candidate {
        registry: registry.to_owned(),
        id: "t:a".to_owned(),
        json: Ok(json.clone()),
    });
    let _ = load(candidates.to_vec(), &Anything);
});
