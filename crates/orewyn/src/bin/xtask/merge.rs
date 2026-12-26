//! Merging pull requests. A failing main does not hold a merge
//! ([ADR-0243](../../docs/adr/ADR-0243-a-failing-main-does-not-pause-merges.md)). A
//! merge that would stop `xtask` from building is refused.

use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::workspace_root;

mod adr;
mod build;

/// `cargo xtask merge <number>`: squash merge.
pub(crate) fn run(args: &[String]) -> Result<()> {
    let number: u64 = args
        .first()
        .context("usage: cargo xtask merge <pull request number>")?
        .parse()
        .context("the pull request number is not a number")?;
    adr::free_numbers(number)?;
    build::xtask_still_builds(&workspace_root(), number)?;
    let path = format!("repos/{{owner}}/{{repo}}/pulls/{number}/merge");
    gh(&["-X", "PUT", &path, "-f", "merge_method=squash"])?;
    eprintln!("merged pull request {number}");
    Ok(())
}

fn gh(args: &[&str]) -> Result<String> {
    let output = Command::new("gh")
        .arg("api")
        .args(args)
        .output()
        .context("running gh")?;
    ensure!(
        output.status.success(),
        "gh api failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
