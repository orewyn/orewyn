//! Writes a `world!` call for each world of `wit/plugin.wit` into `OUT_DIR`, where
//! `guest::worlds` includes it. A later world wins over an earlier one, so each
//! world extends nothing that is stated after it.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::PathBuf;

fn main() -> Result<()> {
    let var = |name| env::var_os(name).ok_or_else(|| Error::new(ErrorKind::NotFound, name));
    let out = PathBuf::from(var("OUT_DIR")?);
    let wit = PathBuf::from(var("CARGO_MANIFEST_DIR")?).join("../../wit/plugin.wit");
    println!("cargo:rerun-if-changed=../../wit/plugin.wit");
    let text = fs::read_to_string(wit)?;
    let worlds: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("world ")?.split_whitespace().next())
        .collect();
    let mut calls = String::new();
    for (i, world) in worlds.iter().enumerate() {
        let mut later = String::new();
        for other in &worlds[i + 1..] {
            write!(later, "feature = {other:?}, ").map_err(Error::other)?;
        }
        let module = world.replace('-', "_");
        writeln!(
            calls,
            "world!(\n    #[cfg(all(feature = {world:?}, not(any({later}))))]\n    \
             {module},\n    {world:?},\n    \"orewyn_shared::guest::{module}\"\n);"
        )
        .map_err(Error::other)?;
    }
    fs::write(out.join("worlds.rs"), calls)
}
