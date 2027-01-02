#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use orewyn_prepared::{Identity, parse};
use orewyn_shared::world::BlockRegistry;

const IDENTITY: Identity<'static> = Identity {
    version: "v",
    extraction: "e",
    code: "c",
};

// Any bytes as a prepared data file, and as the section of the block registry, which the
// SHA-256 of the file would hide from the fuzzer: neither panics.
fuzz_target!(|data: &[u8]| {
    let mut file = data.to_vec();
    if !data.starts_with(b"ORWNPREP") {
        file = b"ORWNPREP\x01\x00v\x01\x00e\x01\x00c".to_vec();
        file.extend_from_slice(data);
    }
    if let Ok(mut prepared) = parse(Cursor::new(file), &IDENTITY) {
        let names: Vec<String> = prepared.names().map(str::to_owned).collect();
        for name in names {
            let _ = prepared.section(&name);
        }
    }
    let _ = postcard::from_bytes::<BlockRegistry>(data);
});
