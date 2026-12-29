use std::collections::BTreeMap;

use super::*;
use crate::plugin::{ContractCatalog, resolve};

struct Catalog;

impl ContractCatalog for Catalog {
    fn exclusive(&self, _: &str) -> Option<bool> {
        Some(false)
    }
}

fn waits_of(plugins: &[(&str, &str)]) -> Vec<Vec<usize>> {
    let manifests: Vec<Manifest> = plugins
        .iter()
        .map(|(id, rest)| {
            let text = format!("id = \"{id}\"\nversion = \"1.0.0\"\n{rest}");
            Manifest::parse(&text).unwrap()
        })
        .collect();
    let graph = resolve(&manifests, &BTreeMap::new(), &Catalog).unwrap();
    waits(&graph, &manifests)
        .into_iter()
        .map(|w| w.into_iter().collect())
        .collect()
}

const PROVIDES: &str = "[provides]\n\"test:greeter/api\" = \"1\"\n";
const USES: &str = "[requires]\n\"test:greeter/api\" = \"^1\"\n";
const DATABASE: &str = "[permissions]\nrequest = [\"host:database/use\"]\n";

#[test]
fn only_plugins_that_can_reach_a_common_plugin_wait_for_one_another() {
    // a and d use the greeter of c, b stands alone.
    let waits = waits_of(&[("t:a", USES), ("t:b", ""), ("t:c", PROVIDES), ("t:d", USES)]);
    assert_eq!(waits, [vec![], vec![], vec![0], vec![0, 2]]);
}

#[test]
fn plugins_that_use_the_database_start_one_after_another() {
    let waits = waits_of(&[("t:a", DATABASE), ("t:b", ""), ("t:c", DATABASE)]);
    assert_eq!(waits, [vec![], vec![], vec![0]]);
}
