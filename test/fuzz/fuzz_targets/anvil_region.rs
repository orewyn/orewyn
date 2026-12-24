#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::storage::anvil::RegionFile;

// Any bytes as a region file: opening and reading every chunk never panics.
fuzz_target!(|data: &[u8]| {
    let dir = std::env::temp_dir().join(format!("orewyn-fuzz-anvil-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("r.0.0.mca");
    if std::fs::write(&path, data).is_err() {
        return;
    }
    if let Ok(mut file) = RegionFile::open(&path) {
        for (x, z) in file.chunks() {
            let _ = file.read_nbt(x, z);
        }
    }
});
