//! Preview: this API can still change.
//!
//! `cargo orewyn new | build | test`: the cargo subcommand for orewyn plugins.
//! It adds nothing that cargo does not do, and prints each cargo command
//! that it runs ([ADR-0070](../../../docs/adr/ADR-0070-cargo-orewyn-and-its-three-commands.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(clippy::print_stderr, reason = "a command line tool talks to its user")]

mod bindings;
mod data;
mod imports;
mod new;
mod package;
mod project;
mod run;
mod skills;
mod test;

use anyhow::{Result, bail};

const USAGE: &str = "usage: cargo orewyn <command>

commands:
  new <name> [--template plugin|contract|provider|mob] [--no-skills]   copy a template into ./<name> and install the agent skills
  build [--release]                                    build the package into target/orewyn/
  test [<name> | --replay <file>]                      build, then run the plugin's own tests, or those matching <name>
  skills                                               update the installed agent skills to the rev of the SDK";

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Cargo runs `cargo-orewyn orewyn <args>`.
    if args.first().is_some_and(|a| a == "orewyn") {
        args.remove(0);
    }
    if let Err(e) = dispatch(&args) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn dispatch(args: &[String]) -> Result<()> {
    let Some((command, rest)) = args.split_first() else {
        bail!("{USAGE}");
    };
    match command.as_str() {
        "new" => new::run(rest),
        "build" => package::run(rest).map(|_| ()),
        "test" => test::run(rest),
        "skills" => skills::run(rest),
        _ => bail!("unknown command {command:?}\n\n{USAGE}"),
    }
}
