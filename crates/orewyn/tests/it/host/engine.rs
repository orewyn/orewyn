//! The engine contracts that `orewyn-plugin` knows are the ones the WIT marks.

use orewyn::plugin::contracts::generated::CONTRACTS;
use orewyn::plugin::ENGINE_CONTRACTS;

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
