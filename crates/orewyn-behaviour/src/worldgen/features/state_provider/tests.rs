use std::path::Path;
use std::sync::Arc;

use serde_json::json;

use super::StateProvider;
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::region::Shared;

#[test]
fn a_name_that_is_a_block_and_a_provider_means_the_provider() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    }
    let shared = Arc::new(
        Shared::load(&dir, &orewyn_datapack::Content::vanilla(&dir).unwrap().tags).unwrap(),
    );
    let lib = Library::new(shared, WorldgenData::new(&dir));
    let parse = |name: &str| StateProvider::parse(&lib, &json!(name)).unwrap();
    assert!(!matches!(
        parse("minecraft:mangrove_propagule"),
        StateProvider::Simple(_)
    ));
    assert!(matches!(parse("minecraft:stone"), StateProvider::Simple(_)));
}
