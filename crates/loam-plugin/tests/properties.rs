//! Properties of toggle resolution and the graph.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod common;

use std::collections::BTreeMap;

use common::{Catalog, manifest};
use loam_plugin::{PluginId, Toggles, resolve};
use proptest::prelude::*;

/// IDs from a tree of three namespaces, with names nested up to three levels.
fn id_strategy() -> impl Strategy<Value = String> {
    (
        prop::sample::select(vec!["a", "b", "c"]),
        prop::collection::vec(prop::sample::select(vec!["x", "y", "z"]), 1..4),
    )
        .prop_map(|(ns, path)| format!("{ns}:{}", path.join("/")))
}

proptest! {
    #[test]
    fn a_child_setting_wins_and_key_order_does_not_matter(
        entries in prop::collection::vec((id_strategy(), any::<bool>()), 0..12),
        probe in id_strategy(),
    ) {
        let forward = Toggles::new(entries.iter().map(|(k, v)| (k.as_str(), *v))).unwrap();
        let reversed = Toggles::new(entries.iter().rev().map(|(k, v)| (k.as_str(), *v))).unwrap();
        // Duplicate keys: the last one wins in each order, so compare the map semantics.
        let mut last: BTreeMap<&str, bool> = BTreeMap::new();
        for (k, v) in &entries { last.insert(k, *v); }
        let dedup = Toggles::new(last.iter().map(|(k, v)| (*k, *v))).unwrap();
        let id: PluginId = probe.parse().unwrap();
        prop_assert_eq!(forward.enabled(&id), dedup.enabled(&id));
        // The nearest setting at or above the ID decides.
        let mut at = Some(id.clone());
        let mut expected = true;
        while let Some(cur) = at {
            if let Some(v) = last.get(cur.as_str()) { expected = *v; break; }
            at = cur.parent();
        }
        prop_assert_eq!(dedup.enabled(&id), expected);
        // Reversed duplicates may differ in value, never in being order-free for unique keys.
        if last.len() == entries.len() {
            prop_assert_eq!(reversed.enabled(&id), forward.enabled(&id));
        }
    }

    #[test]
    fn resolution_does_not_depend_on_load_order(order in Just((0..5usize).collect::<Vec<_>>()).prop_shuffle()) {
        let all = vec![
            manifest("x:p", "[provides]\n\"t:b/api\" = \"1\""),
            manifest("x:q", "[provides]\n\"t:a/api\" = \"1\""),
            manifest("x:r", "[requires]\n\"t:b/api\" = \"1\"\n[optional]\n\"t:a/api\" = \"1\""),
            manifest("x:s", "[requires]\n\"t:b/api\" = \"1\""),
            manifest("x:t", "[optional]\n\"t:a/api\" = \"1\""),
        ];
        let shuffled: Vec<_> = order.iter().map(|&i| all[i].clone()).collect();
        let mut off = BTreeMap::new();
        off.insert("x:q".parse().unwrap(), "off".to_owned());
        prop_assert_eq!(
            resolve(&all, &off, &Catalog),
            resolve(&shuffled, &off, &Catalog)
        );
        // The same holds when the graph is broken.
        let mut broken = all;
        broken.push(manifest("x:u", "[requires]\n\"t:c/api\" = \"1\""));
        let mut broken_shuffled: Vec<_> = order.iter().map(|&i| broken[i].clone()).collect();
        broken_shuffled.push(broken[5].clone());
        prop_assert_eq!(
            resolve(&broken, &BTreeMap::new(), &Catalog),
            resolve(&broken_shuffled, &BTreeMap::new(), &Catalog)
        );
    }
}
