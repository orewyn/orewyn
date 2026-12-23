//! `cargo xtask client-check`: start an instance and the real Minecraft client on it, drive the
//! client through what an instance does, and write a report with one screenshot and one result
//! for each step (ADR 0600). Nothing it downloads is committed (ADR 0012).

mod agent;
mod driver;
mod fetch;
mod report;
mod run;
mod steps;

use anyhow::{Result, bail};

use crate::{flag_value, workspace_root};

pub fn run(args: &[String]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the Minecraft client needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    let root = workspace_root();
    let options = run::Options {
        java: flag_value(args, "--java")
            .map(String::from)
            .or_else(|| std::env::var("JAVA").ok())
            .unwrap_or_else(|| "java".to_owned()),
        version: flag_value(args, "--version").map_or_else(
            || crate::reference::target_version(&root),
            |v| Ok(v.to_owned()),
        )?,
        out: flag_value(args, "--out").map_or_else(|| root.join("target/client-check"), Into::into),
        only: flag_value(args, "--step").map(String::from),
        root,
    };
    run::check(&options)
}
