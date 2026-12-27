//! Properties of toggle resolution and the graph.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::collections::BTreeMap;

use common::{Catalog, manifest};
use orewyn_contracts::{Manifest, PluginId, Toggles, resolve};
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

mod report {
    use std::collections::BTreeMap;

    use orewyn_contracts::{Band, Manifest, PluginId, conflict_report};
    use proptest::prelude::*;

    fn plugin(n: usize, fields: &[&str]) -> Manifest {
        let sets: Vec<String> = fields.iter().map(|f| format!("\"{f}\"")).collect();
        Manifest::parse(&format!(
            "id = \"t:p{n}\"\nversion = \"1.0.0\"\n\
             [events.\"orewyn:status/ping\"]\nsets = [{}]\n",
            sets.join(", ")
        ))
        .unwrap()
    }

    proptest! {
        #[test]
        fn the_conflicts_do_not_depend_on_the_order_of_plugins_or_keys(
            picks in prop::collection::vec((prop::collection::vec(prop::sample::select(vec!["motd", "max", "online"]), 0..3), 0usize..4), 1..7),
            rotate in 0usize..7,
        ) {
            let plugins: Vec<Manifest> = picks.iter().enumerate().map(|(n, (f, _))| plugin(n, f)).collect();
            let bands: Vec<(PluginId, Band)> = picks
                .iter()
                .enumerate()
                .map(|(n, (_, b))| (format!("t:p{n}").parse().unwrap(), [Band::Admin, Band::Protection, Band::Gameplay, Band::Cosmetic][*b]))
                .collect();
            let forward: BTreeMap<_, _> = bands.iter().cloned().collect();
            let backward: BTreeMap<_, _> = bands.iter().rev().cloned().collect();
            let refs: Vec<&Manifest> = plugins.iter().collect();
            let mut shuffled = refs.clone();
            shuffled.reverse();
            let k = rotate % shuffled.len();
            shuffled.rotate_left(k);
            prop_assert_eq!(conflict_report(&refs, &forward, &[]), conflict_report(&shuffled, &backward, &[]));
        }
    }
}

proptest! {
    #[test]
    fn any_manifest_input_is_read_or_refused(
        text in any::<String>(),
        bytes in prop::collection::vec(any::<u8>(), 0..256),
        table in "events\\.\"orewyn:status/ping\"|events\\.defines\\.\"f:z/e\"|provides|requires|commands|config",
    ) {
        let _ = Manifest::parse(&text);
        let _ = Manifest::parse(&format!("id = \"f:z\"\nversion = \"1.0.0\"\n[{table}]\n{text}"));
        let _ = orewyn_contracts::manifests_from_section(&bytes);
        let _ = orewyn_contracts::manifests_from_section(text.as_bytes());
        let _ = orewyn_contracts::manifests_from_wasm(&bytes);
        let component = [&b"\0asm\x0d\0\x01\0"[..], &bytes].concat();
        let _ = orewyn_contracts::manifests_from_wasm(&component);
    }
}
