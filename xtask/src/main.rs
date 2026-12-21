//! Developer tasks for Loam. Run with `cargo xtask <task>`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bench;
mod capture;
mod check;
mod codegen;
mod contracts;
mod docs;
mod engine_examples;
mod events;
mod extract_data;
mod foundation_fixture;
mod guides;
mod layering;
mod plugins;
mod reference;
mod replay;
mod skills;
mod standards;
mod templates;
mod upgrades;

use std::path::PathBuf;

use anyhow::{Result, bail};

const USAGE: &str = "usage: cargo xtask <task>

tasks:
  check [--fast]          every check a commit must pass (--fast skips tests and the bench gate)
  bench [--accept]        every benchmark scenario at its full sizes; --accept writes the baseline of this machine
  replay <file> [options] run a recording again with no network and compare each tick (--config <file>, --full)
  commit-msg <file>       check a commit message (the commit-msg hook)
  install-hooks           use the git hooks in .githooks/
  codegen [--check]       generate crates/loam-protocol/src/generated/ from schema/java/
  contracts [--check]     generate contract traits and guest bindings from wit/
  plugins                 build the test and example plugins (wasm32-wasip2) into plugins/target/
  skills [--accept <name>] check the agent skills in skills/ against the SDK, templates and docs; --accept records that you read a skill against a change
  skills-examples         build and test each skill example, and check that cargo loam new installs the skills
  docs [--check]          generate docs/reference/
  extract-data [options]  download the vanilla server and extract data into data/vanilla/
      --version <id>      the release to extract (default: the latest release)
      --java <path>       the java binary to run the data generator (default: $JAVA or java)
  reference-chunks [options] record reference chunks from the vanilla server into data/vanilla/<version>/reference/
      --accept-eula       accept the Minecraft EULA (required)
      --set <name>        terrain or features (default: both)
      --seed <n>          one seed instead of the three fixed ones
      --quick             a small chunk set, to try the recorder
      --verify <world>    open a world folder in the vanilla server and load every stored chunk
      --version <id>, --java <path>  as for capture
  reference-upgrades [options] record old worlds and vanilla's upgrade of them (input, forced, expected) into data/vanilla/<version>/reference/upgrade/
      --accept-eula       accept the Minecraft EULA (required)
      --version <id>      one old version instead of the fixed list
      --java <path>       a Java to try before the ones found on this machine
  capture [options]       record the vanilla server's traffic into data/vanilla/<version>/captures/
      --version <id>      the release (default: the schema's target)
      --accept-eula       accept the Minecraft EULA, which the vanilla server needs (required)
      --seconds <n>       seconds of play to record (default: 10)
      --java <path>       the java binary (default: $JAVA or java)";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (task, rest) = args
        .split_first()
        .map_or(("", &[][..]), |(t, r)| (t.as_str(), r));
    match task {
        "check" => check::run(rest),
        "commit-msg" => check::commit_msg(rest),
        "install-hooks" => check::install_hooks(),
        "codegen" => codegen::run(rest),
        "contracts" => contracts::run(rest),
        "plugins" => plugins::run(rest),
        "docs" => docs::run(rest),
        "extract-data" => extract_data::run(rest),
        "capture" => capture::run(rest),
        "reference-chunks" => reference::run(rest),
        "reference-upgrades" => upgrades::run(rest),
        "bench" => bench::run(rest),
        "replay" => replay::run(rest),
        "templates" => templates::run(),
        "skills" => skills::run(rest),
        "skills-examples" => skills::examples::run(),
        _ => bail!("unknown task {task:?}\n\n{USAGE}"),
    }
}

/// The workspace root, two levels above this crate's manifest.
fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .map_or_else(|| manifest.clone(), PathBuf::from)
}

/// Returns the value after `flag` in `args`, if present.
fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i.checked_add(1)?))
        .map(String::as_str)
}
