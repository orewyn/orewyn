//! Developer tasks for orewyn. Run with `cargo xtask <task>`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(clippy::print_stderr, reason = "a command line tool talks to its user")]

mod behaviour;
mod bench;
mod capture;
mod cargo_orewyn;
mod check;
mod client;
mod codegen;
mod commit_msg;
mod compare;
mod components;
mod contracts;
mod docs;
mod engine_plugins;
mod events;
mod extract_data;
mod files;
mod foundation_fixture;
mod fuzz;
mod guides;
mod hooks;
mod layering;
mod locate;
mod merge;
mod parity;
mod plugins;
mod query;
pub(crate) mod reference;
mod replay;
mod selector;
mod skills;
mod slime_tool;
mod standards;
mod templates;
mod upgrades;
mod vanilla;
mod workspace;

use std::path::PathBuf;

use anyhow::{Result, bail};

const USAGE: &str = "usage: cargo xtask <task>

tasks:
  check [--changed] [--fast]
                          every check (--changed: only what differs from origin/main, as the git hooks do;
                          --fast: no tests); installs the git hooks
  merge <number>          squash merge a pull request
  bench [--accept]        every benchmark scenario at its full sizes; --accept writes the baseline of this machine
  bench --gate            the bench gate: growth curves and codecs, on a lighter build
  replay <file> [options] run a recording again with no network and compare each tick (--config <file>, --full)
  fuzz [--seconds N] [targets...]
                          run each target of test/fuzz/fuzz_targets/ (default: all, 60 s each; needs nightly and cargo-fuzz)
  commit-msg <file>       check a commit message (the commit-msg hook)
  install-hooks           use the git hooks in .githooks/ (cargo xtask check does this too)
  codegen [--check]       generate crates/orewyn/src/protocol/generated/ from schema/java/
  contracts [--check]     generate contract traits and guest bindings from wit/
  plugins                 build the test and first-party plugins (wasm32-wasip2) into test/plugins/target/
  skills [--accept <name>] check the agent skills in skills/ against the SDK, templates and docs; --accept records that you read a skill against a change
  skills-examples         build and test each skill example, and check that cargo orewyn new installs the skills
  skill-eval <list | setup <task> <dir> | check <task> <dir>>
                          the manual skill evaluation: make the project and prompt of a task, score what an agent did
  docs [--check]          generate docs/reference/
  sync-locks              resolve the lock files of the plugin crates again from Cargo.lock
  extract-data [options]  download the vanilla server and extract data into data/vanilla/
      --version <id>      the release to extract (default: the latest release)
      --java <path>       the java binary to run the data generator (default: $JAVA or java)
  client-check --accept-eula [options]
                          drive the real Minecraft client on an instance and write a report with screenshots
                          (--java <path>, --out <dir>, --step <name>, --version <id>)
  screenshot --accept-eula [options]
                          join a running offline instance as orewyn_camera and save a screenshot
                          (--address <host:port>, --out <png>, --follow, --distance <chunks>, --java, --version)
  compare --accept-eula [options]  orewyn against the vanilla server: start, join, chunks, ticks, CPU, memory
  reference-chunks [options] record reference chunks from the vanilla server into data/vanilla/<version>/reference/
      --accept-eula       accept the Minecraft EULA (required)
      --dimension <name>  overworld (default) or nether
      --set <name>        terrain or features (default: both)
      --seed <n>          one seed instead of the three fixed ones
      --entities          record entity and POI files instead, and reopen orewyn's rewrite in vanilla
      --quick             a small chunk set, to try the recorder
      --verify <world>    open a world folder in the vanilla server and load every stored chunk
      --version <id>, --java <path>  as for capture
  parity [options]        compare generated chunks with the recorded reference chunks (release build)
      --dimension <name>  overworld or nether (default: both)
      --full              every recorded chunk, not a sample
  behaviour-record [options] run the circuit cases in the vanilla server and write their recordings
  path-record [options]      ask the mobs of the vanilla server for the paths of tests/path
  ray-record [options]       ask vanilla's clip what the rays of tests/rays hit
  ai-record [options]        play the goal and brain cases on the vanilla server's classes
  movement-record [options]  walk the movement cases in --dir with the vanilla player and write their recordings
  combat-record [options]    fight the combat cases in the vanilla server and write their recordings
  food-record [options]      starve, feed and heal a vanilla player and write the recordings
  anvil-record [options]     work the anvil cases on a vanilla anvil and write the recordings
  falling-record [options]   drop the falling block cases in the vanilla server and write their recordings
  lightning-record [options] strike lightning in the vanilla server and write the recordings
  projectile-record [options]  throw the projectile cases in the vanilla server and write their recordings
      --accept-eula       accept the Minecraft EULA (required)
      --version <id>, --java <path>  as for capture
  slime-tool [--java <path>] fetch the Slime tool that the tests of slime:storage check against
  components-record [options] record what vanilla saves and sends for each item component
      --version <id>, --java <path>  as for extract-data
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
        "merge" => merge::run(rest),
        "commit-msg" => commit_msg::run(rest),
        "install-hooks" => hooks::install(),
        "codegen" => codegen::run(rest),
        "fuzz" => fuzz::run(rest),
        "contracts" => contracts::run(rest),
        "plugins" => plugins::run(rest),
        "docs" => docs::run(rest),
        "extract-data" => extract_data::run(rest),
        "behaviour-record" => behaviour::run(rest),
        "movement-record" => behaviour::movement(rest),
        "path-record" => behaviour::path(rest),
        "ray-record" => behaviour::rays(rest),
        "ai-record" => behaviour::ai(rest),
        "falling-record" => behaviour::falling(rest),
        "lightning-record" => behaviour::lightning(rest),
        "projectile-record" => behaviour::projectile(rest),
        "combat-record" => behaviour::combat(rest),
        "food-record" => behaviour::food(rest),
        "anvil-record" => behaviour::anvil(rest),
        "locate-record" => locate::run(rest),
        "query-record" => query::run(rest),
        "selector-record" => selector::run(rest),
        "components-record" => components::run(rest),
        "slime-tool" => slime_tool::run(rest),
        "capture" => capture::run(rest),
        "reference-chunks" => reference::run(rest),
        "parity" => parity::run(rest),
        "reference-upgrades" => upgrades::run(rest),
        "bench" => bench::run(rest),
        "client-check" => client::run(rest),
        "screenshot" => client::screenshot(rest),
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
