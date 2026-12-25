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

use anyhow::Result;

pub use screenshot::run as screenshot;

use crate::{flag_value, vanilla, workspace_root};

pub fn run(args: &[String]) -> Result<()> {
    vanilla::accept_eula(args, "Minecraft client")?;
    let root = workspace_root();
    let options = run::Options {
        java: vanilla::java(args),
        version: vanilla::version(args, &root)?,
        out: flag_value(args, "--out").map_or_else(|| root.join("target/client-check"), Into::into),
        only: flag_value(args, "--step").map(String::from),
        root,
    };
    run::check(&options)
}
