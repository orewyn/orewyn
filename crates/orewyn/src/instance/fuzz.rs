//! The way in for the fuzz targets (`test/fuzz`) to readers that have no public API.

use std::path::Path;

use crate::instance::{functions, game_tests};
use crate::model::GameTests as _;

/// Reads the data packs of the world folder `world` as an instance does: its functions and
/// function tags, then the test instance `test` with its environment and structure, and
/// the structure `structure`.
pub fn data_packs(world: &Path, test: &str, structure: &str) {
    drop(functions::read(world));
    let tests = game_tests::of_world(world.to_owned());
    drop(tests.find(test));
    drop(tests.structure(structure));
}
