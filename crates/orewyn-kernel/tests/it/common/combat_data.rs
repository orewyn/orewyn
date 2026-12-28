//! The combat data that the tests of hits and of replays read.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use orewyn_kernel::combat::CombatData;

/// The combat data of the newest extracted game version.
pub fn combat_data() -> &'static CombatData {
    static DATA: OnceLock<CombatData> = OnceLock::new();
    DATA.get_or_init(|| CombatData::load(&vanilla_data()).expect("combat data"))
}

/// The folder of the newest extracted game version.
pub fn vanilla_data() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    std::fs::read_dir(&root)
        .expect("data/vanilla")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.is_dir())
        .max()
        .expect("run `cargo xtask extract-data`")
}
