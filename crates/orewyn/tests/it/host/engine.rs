//! The engine contracts that `orewyn-plugin` knows are the ones the WIT marks.

use orewyn::plugin::contracts::generated::CONTRACTS;
use orewyn::plugin::{ContractCatalog, ENGINE_CONTRACTS, Manifest, resolve};
use std::collections::BTreeMap;

/// The contracts that `wit/` defines.
struct Defined;

impl ContractCatalog for Defined {
    fn exclusive(&self, contract: &str) -> Option<bool> {
        CONTRACTS
            .iter()
            .find(|c| c.id == contract)
            .map(|c| c.exclusive)
    }
}

#[test]
fn the_engine_list_matches_the_marks_in_wit() {
    let mut marked: Vec<&str> = CONTRACTS
        .iter()
        .filter(|c| c.engine)
        .map(|c| c.id)
        .collect();
    let mut known: Vec<&str> = ENGINE_CONTRACTS.to_vec();
    marked.sort_unstable();
    known.sort_unstable();
    assert_eq!(
        marked, known,
        "update ENGINE_CONTRACTS in crates/orewyn/src/plugin/manifest/kinds.rs to match the `orewyn:contract engine` marks in wit/"
    );
}

#[test]
fn the_motion_contract_is_exclusive_and_the_collision_contract_is_shared() {
    let get = |id: &str| CONTRACTS.iter().find(|c| c.id == id).map(|c| c.exclusive);
    assert_eq!(get("test:engine-motion/api"), Some(true));
    assert_eq!(get("test:engine-collision/api"), Some(false));
}

#[test]
fn an_extension_of_a_removed_contract_is_refused_and_named() {
    for removed in [
        "orewyn:world-storage/api",
        "orewyn:lighting/api",
        "orewyn:world-upgrade/api",
        "orewyn:service-storage/api",
    ] {
        let manifest = Manifest::parse(&format!(
            "id = \"acme:old\"\nversion = \"0.1.0\"\nkind = \"extension\"\n\
             [provides]\n\"{removed}\" = \"0.1\"\n",
        ))
        .unwrap();
        let err = resolve(&[manifest], &BTreeMap::new(), &Defined).unwrap_err();
        assert!(err.to_string().contains(removed), "{err}");
    }
}
