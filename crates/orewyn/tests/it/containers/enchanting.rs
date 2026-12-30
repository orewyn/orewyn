//! The saved level and seed of a player, which the tests of stations set.

use std::io::Write as _;
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::read_gzip_nbt;

/// Sets the level and the enchantment seed in the one saved player of `save`.
pub(crate) fn set_experience(save: &Path, level: i32, seed: i32) {
    let mut files = std::fs::read_dir(save.join("players/data")).unwrap();
    let path = files.next().unwrap().unwrap().path();
    let mut root = read_gzip_nbt(&path).unwrap();
    root.insert("XpLevel", Nbt::Int(level));
    root.insert("XpSeed", Nbt::Int(seed));
    write_gzip_nbt(&path, &root);
}

/// Writes a gzipped NBT file, as vanilla saves its data.
pub(crate) fn write_gzip_nbt(path: &Path, root: &NbtCompound) {
    let mut raw = Vec::new();
    root.encode_named("", &mut raw);
    let mut gz = GzEncoder::new(std::fs::File::create(path).unwrap(), Compression::default());
    gz.write_all(&raw).unwrap();
    gz.finish().unwrap();
}
