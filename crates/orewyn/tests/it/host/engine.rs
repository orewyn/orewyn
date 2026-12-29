//! The engine contracts of the core, as `wit/` defines them.

use orewyn::plugin::contracts::generated::CONTRACTS;
use orewyn::plugin::{ContractCatalog, Manifest, resolve};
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
            "id = \"acme:old\"\nversion = \"0.1.0\"\n\
             [provides]\n\"{removed}\" = \"0.1\"\n",
        ))
        .unwrap();
        let err = resolve(&[manifest], &BTreeMap::new(), &Defined).unwrap_err();
        assert!(err.to_string().contains(removed), "{err}");
    }
}
