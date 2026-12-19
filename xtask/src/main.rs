//! Developer tasks for Loam. Run with `cargo xtask <task>`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod extract_data;

use std::path::PathBuf;

use anyhow::{Result, bail};

const USAGE: &str = "usage: cargo xtask <task>

tasks:
  codegen [--check]       generate crates/loam-protocol/src/generated/ from schema/java/
  docs [--check]          generate docs/reference/
  extract-data [options]  download the vanilla server and extract data into data/vanilla/
      --version <id>      the release to extract (default: the latest release)
      --java <path>       the java binary to run the data generator (default: $JAVA or java)";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (task, rest) = args
        .split_first()
        .map_or(("", &[][..]), |(t, r)| (t.as_str(), r));
    match task {
        "extract-data" => extract_data::run(rest),
        _ => bail!("unknown task {task:?}\n\n{USAGE}"),
    }
}

/// The workspace root, two levels above this crate's manifest.
fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().map_or(manifest.clone(), PathBuf::from)
}

/// Returns the value after `flag` in `args`, if present.
fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i.checked_add(1)?))
        .map(String::as_str)
}
