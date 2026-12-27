#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::storage::anvil::RegionFile;

const SECTOR: usize = 4096;

// Any bytes as a region file, and as the sectors of the first chunk behind a header that names
// them, so that the fuzzer gets past the header. Opening and reading every chunk never panics.
fuzz_target!(|data: &[u8]| {
    let dir = std::env::temp_dir().join(format!("orewyn-fuzz-anvil-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("r.0.0.mca");
    for file in [data.to_vec(), one_chunk(data)] {
        if std::fs::write(&path, file).is_err() {
            return;
        }
        if let Ok(mut region) = RegionFile::open(&path) {
            for (x, z) in region.chunks() {
                let _ = region.read_nbt(x, z);
            }
        }
    }
});

/// A header whose first entry names the sectors after it, which hold `chunk`: the length of
/// the payload, its compression type and its bytes.
fn one_chunk(chunk: &[u8]) -> Vec<u8> {
    let count = u8::try_from(chunk.len().div_ceil(SECTOR).max(1)).unwrap_or(u8::MAX);
    let mut file = vec![0; 2 * SECTOR];
    // Three bytes of the offset in sectors, then the number of sectors.
    file[..4].copy_from_slice(&[0, 0, 2, count]);
    file.extend_from_slice(chunk);
    file.resize(2 * SECTOR + usize::from(count) * SECTOR, 0);
    file
}
