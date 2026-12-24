#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::storage::anvil::{LinearRegion, RegionContainer};

// Any bytes as a Linear file, and as the body of one of each layout, so that the fuzzer gets
// past the signatures: opening and reading every chunk never panics.
fuzz_target!(|data: &[u8]| {
    let dir = std::env::temp_dir().join(format!("orewyn-fuzz-linear-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("r.0.0.linear");
    let signature = 0xc3ff_1318_3cca_9d9a_u64.to_be_bytes();
    let wrapped = |version: u8| [&signature[..], &[version], data, &signature[..]].concat();
    for file in [data.to_vec(), wrapped(1), wrapped(3)] {
        if std::fs::write(&path, file).is_err() {
            return;
        }
        if let Ok(mut region) = LinearRegion::open(&path, false)
            && let Ok(chunks) = region.chunks()
        {
            for (x, z) in chunks {
                let _ = region.read_nbt(x, z);
            }
        }
    }
});
