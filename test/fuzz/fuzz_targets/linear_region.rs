#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::storage::anvil::{LinearRegion, RegionContainer};
use xxhash_rust::xxh64::xxh64;

// Any bytes as a Linear file, and as the body of one of each layout, so that the fuzzer gets
// past the signatures; and as the chunk data of a bucket, compressed and hashed, so that it
// gets into the reader of a bucket. Opening and reading every chunk never panics.
fuzz_target!(|data: &[u8]| {
    let dir = std::env::temp_dir().join(format!("orewyn-fuzz-linear-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("r.0.0.linear");
    let signature = 0xc3ff_1318_3cca_9d9a_u64.to_be_bytes();
    let wrapped = |version: u8| [&signature[..], &[version], data, &signature[..]].concat();
    let mut files = vec![data.to_vec(), wrapped(1), wrapped(3)];
    if let Ok(bucket) = orewyn::storage::zstd::compress(data) {
        files.push(one_bucket(&signature, &bucket));
    }
    for file in files {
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

/// A grid file of 32 by 32 buckets of one chunk each, where only the first bucket has data.
fn one_bucket(signature: &[u8], bucket: &[u8]) -> Vec<u8> {
    // Version, newest timestamp, grid, region, bitmap of stored chunks, no features.
    let mut file = [signature, &[3], &[0; 8], &[32], &[0; 8 + 128 + 1]].concat();
    let size = u32::try_from(bucket.len()).unwrap_or(u32::MAX);
    file.extend([&size.to_be_bytes()[..], &[3], &xxh64(bucket, 0).to_be_bytes()].concat());
    // The sizes, levels and hashes of the other buckets.
    file.resize(file.len() + 1023 * 13, 0);
    file.extend_from_slice(bucket);
    file.extend_from_slice(signature);
    file
}
