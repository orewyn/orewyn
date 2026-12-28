//! Developer tasks for Orewyn. Run with `cargo xtask <task>`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(clippy::print_stderr, reason = "a command line tool talks to its user")]

mod bench;
mod capture;
mod cargo_orewyn;
mod check;
mod codegen;
mod commit_msg;
mod compare;
mod docs;
mod engine_plugins;
mod events;
mod extract_data;
mod files;
mod fuzz;
mod guides;
mod hooks;
mod instance_files;
mod layering;
mod locate;
mod markers;
mod merge;
mod plugins;
mod provider_fixture;
mod query;
pub(crate) mod reference;
mod replay;
mod selector;
mod skills;
mod standards;
mod templates;
mod upgrades;
mod vanilla;
mod workspace;
mod worlds;

use std::path::PathBuf;

use anyhow::{Result, bail};

const USAGE: &str = "usage: cargo xtask <task>

tasks:
  check [--changed] [--fast | --tests]
                          every check (--changed: only what differs from origin/main, as the git hooks do;
                          --fast: no tests; --tests: only the tests); installs the git hooks
  shards [--changed] --out <folder>
                          build the tests (--changed: those that a change can break) and split them over runners, for GitHub Actions
  test-times <run id>     write .config/test-times.toml, which balances the shards, from a run of every test
  merge <number>          merge a pull request through the merge queue, once its checks pass
  bench [--accept]        every benchmark scenario at its full sizes; --accept writes the baseline of this machine
  bench --gate            the bench gate: growth curves and codecs, on a lighter build
  replay <file> [options] run a recording again with no network and compare each tick (--config <file>, --full)
  fuzz [--seconds N] [targets...]
                          run each target of test/fuzz/fuzz_targets/ (default: all, 60 s each; needs nightly and cargo-fuzz)
  commit-msg <file>       check a commit message (the commit-msg hook)
  install-hooks           use the git hooks in .githooks/ (cargo xtask check does this too)
  codegen                 check schema/java/; the build generates the codecs from it
  plugins                 build the test and first-party plugins (wasm32-wasip2) into test/plugins/target/
  skills [--accept <name>] check the agent skills in skills/ against the SDK, templates and docs; --accept records that you read a skill against a change
  skills-examples         build and test each skill example, and check that cargo orewyn new installs the skills
  skill-eval <list | setup <task> <dir> | check <task> <dir>>
                          the manual skill evaluation: make the project and prompt of a task, score what an agent did
  docs [--check]          generate docs/reference/
  sync-locks              resolve the lock files outside the workspace again from Cargo.lock
  extract-data [options]  download the vanilla server and extract data into data/vanilla/
      --version <id>      the release to extract (default: the latest release)
      --java <path>       the java binary to run the data generator (default: $JAVA or java)
  compare --accept-eula [options]  Orewyn against the vanilla server: start, join, chunks, ticks, CPU, memory
  reference-chunks [options] record reference chunks from the vanilla server into data/vanilla/<version>/reference/
      --accept-eula       accept the Minecraft EULA (required)
      --dimension <name>  overworld (default) or nether
      --set <name>        terrain or features (default: both)
      --seed <n>          one seed instead of the three fixed ones
      --entities          record entity and POI files instead, and reopen Orewyn's rewrite in vanilla
      --quick             a small chunk set, to try the recorder
      --verify <world>    open a world folder in the vanilla server and load every stored chunk
      --version <id>, --java <path>  as for capture
  reference-upgrades [options] record old worlds and vanilla's upgrade of them (input, forced, expected) into data/vanilla/<version>/reference/upgrade/
      --accept-eula       accept the Minecraft EULA (required)
      --version <id>      one old version instead of the fixed list
      --java <path>       a Java to try before the ones found on this machine
  locate-record [options]    ask the vanilla server `locate poi` on the blocks of the locate cases
  query-record [options]     ask the vanilla server what the Query cases send
  selector-record [options]  ask the vanilla server what the selector cases mean
      --accept-eula, --version <id>, --java <path>  as for capture
      --accept-eula       accept the Minecraft EULA (required)
      --version <id>, --java <path>  as for capture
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
        "shards" => check::shards::run(rest),
        "test-times" => check::shards::times::record(rest),
        "merge" => merge::run(rest),
        "commit-msg" => commit_msg::run(rest),
        "install-hooks" => hooks::install(),
        "codegen" => codegen::run(rest),
        "fuzz" => fuzz::run(rest),
        "plugins" => plugins::run(rest),
        "docs" => docs::run(rest),
        "extract-data" => extract_data::run(rest),
        "locate-record" => locate::run(rest),
        "query-record" => query::run(rest),
        "selector-record" => selector::run(rest),
        "capture" => capture::run(rest),
        "reference-chunks" => reference::run(rest),
        "reference-upgrades" => upgrades::run(rest),
        "bench" => bench::run(rest),
        "compare" => compare::run(rest),
        "replay" => replay::run(rest),
        "templates" => templates::run(),
        "skills" => skills::run(rest),
        "skill-eval" => skills::eval::run(rest),
        "skills-examples" => skills::examples::run(),
        "sync-locks" => standards::sync_locks(&workspace_root()),
        _ => bail!("unknown task {task:?}\n\n{USAGE}"),
    }
}

/// The workspace root, two levels above the manifest of `orewyn`.
fn workspace_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(2)
        .map_or_else(|| manifest.clone(), PathBuf::from)
}

/// Returns the value after `flag` in `args`, if present.
fn flag_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i.checked_add(1)?))
        .map(String::as_str)
}
