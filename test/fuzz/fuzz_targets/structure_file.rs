//! Structure templates and schematics, as NBT, gzip NBT and JSON: any bytes are an error
//! or a structure, never a panic.
#![no_main]

use std::path::Path;

use libfuzzer_sys::fuzz_target;
use orewyn::storage::anvil::{parse_structure, parse_structure_json, structure_file_json};
use orewyn_shared::nbt::gzip;
use orewyn_shared::schematic::Schematic;
use orewyn_shared::structure_file::Structure;

fuzz_target!(|data: &[u8]| {
    let path = Path::new("fuzz.nbt");
    let _ = Schematic::from_nbt(data);
    let _ = Structure::from_nbt(data);
    // Random bytes are seldom gzip, so the input is also wrapped.
    for bytes in [data.to_vec(), gzip::deflate(data)] {
        let _ = Schematic::read(&bytes);
        let _ = Structure::read(&bytes);
        let _ = parse_structure(&bytes, path);
        let _ = structure_file_json(&bytes, path);
    }
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = parse_structure_json(text, path);
    }
});
