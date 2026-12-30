//! An instance reads the block states of features once, whatever reads them.

use std::sync::Arc;

use orewyn::vanilla::worldgen::features::library_of;

use crate::common::vanilla;

#[test]
fn the_block_states_outlive_the_library_that_read_them() {
    let (dir, tags) = (vanilla::dir(), orewyn_datapack::Tags::default());
    let read = || library_of(&dir, &tags).expect("run `cargo xtask extract-data`");
    // What holds only the block states, as the facts of `host:registry` do.
    let held = Arc::clone(&read().shared.registry);
    assert!(Arc::ptr_eq(&held, &read().shared.registry));
}
