//! Merging pull requests. A failing main does not hold a merge
//! ([ADR-0243](../../docs/adr/ADR-0243-a-failing-main-does-not-pause-merges.md)). A
//! merge that would stop `xtask` from building is refused, and so is one of a pull
//! request with conflict markers.

use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::workspace_root;

mod adr;
mod build;
mod markers;

/// `cargo xtask merge <number>`: squash merge.
pub(crate) fn run(args: &[String]) -> Result<()> {
    let number: u64 = args
        .first()
        .context("usage: cargo xtask merge <pull request number>")?
        .parse()
        .context("the pull request number is not a number")?;
    let added = adr::added(number)?;
    adr::free_numbers(&added, "main")?;
    build::fetch(&workspace_root(), number)?;
    markers::refuse(&workspace_root(), build::MAIN, build::HEAD)?;
    build::xtask_still_builds(&workspace_root())?;
    // The build takes minutes, in which another merge can take the number.
    adr::free_numbers(&added, "main")?;
    let path = format!("repos/{{owner}}/{{repo}}/pulls/{number}/merge");
    let squash = "merge_method=squash";
    let merged = gh(&["-X", "PUT", &path, "-f", squash, "--jq", ".sha"])?;
    eprintln!("merged pull request {number}");
    // Two merges can still pass at once. The later commit holds both records.
    adr::free_numbers(&added, merged.trim()).context(
        "the pull request is merged, but another merge took its ADR number at the same time: \
         rename its record to a free number in a new pull request (docs/adr/README.md)",
    )?;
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
