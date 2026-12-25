//! NBT files as a plugin or a world editor's format reads them: bad bytes are an error,
//! never a panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn_shared::nbt::{self, gzip};

fuzz_target!(|data: &[u8]| {
    let inflated = gzip::inflate(data, 1 << 20);
    if let Ok(root) = nbt::read(inflated.as_deref().unwrap_or(data)) {
        let mut out = Vec::new();
        nbt::write(&root, &mut out);
    }
    let _ = nbt::read_unnamed(data);
});
