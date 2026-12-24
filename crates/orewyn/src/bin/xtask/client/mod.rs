//! `cargo xtask client-check`: start an instance and the real Minecraft client on it, drive the
//! client through what an instance does, and write a report with one screenshot and one result
//! for each step (ADR 0600). Nothing it downloads is committed (ADR 0012).

mod agent;
mod driver;
mod fetch;
mod launch;
mod report;
mod run;
mod screenshot;
mod steps;

use std::path::Path;

use anyhow::{Result, bail};

pub use screenshot::run as screenshot;

use crate::{flag_value, workspace_root};

/// The client is Mojang's, so both tasks need the EULA.
fn accepted(args: &[String]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the Minecraft client needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    Ok(())
}

/// `--java`, `$JAVA` or `java`.
fn java(args: &[String]) -> String {
    flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned())
}

/// `--version`, or the release that the schema targets.
fn version(args: &[String], root: &Path) -> Result<String> {
    flag_value(args, "--version").map_or_else(
        || crate::reference::target_version(root),
        |v| Ok(v.to_owned()),
    )
}

pub fn run(args: &[String]) -> Result<()> {
    accepted(args)?;
    let root = workspace_root();
    let options = run::Options {
        java: java(args),
        version: version(args, &root)?,
        out: flag_value(args, "--out").map_or_else(|| root.join("target/client-check"), Into::into),
        only: flag_value(args, "--step").map(String::from),
        root,
    };
    run::check(&options)
}
