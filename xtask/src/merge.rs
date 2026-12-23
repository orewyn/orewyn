//! Merging pull requests, and the pause while main is failing
//! ([ADR 0360](../../docs/adr/0360-check-what-changed-and-watch-main.md)).
//!
//! An open issue with the label [`BROKEN`] means the full check fails on main.
//! `cargo xtask merge` refuses then, except for a pull request labelled
//! [`FIX`]. The thread that watches main opens and closes the issue.

use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

mod adr;

/// The label of the issue that says main is failing.
const BROKEN: &str = "main-broken";
/// The label of a pull request that repairs main.
const FIX: &str = "fixes-main";

/// `cargo xtask merge <number>`: squash merge, unless merges are paused.
pub fn run(args: &[String]) -> Result<()> {
    let number: u64 = args
        .first()
        .context("usage: cargo xtask merge <pull request number>")?
        .parse()
        .context("the pull request number is not a number")?;
    let broken = open_issues()?;
    let labels = format!("repos/{{owner}}/{{repo}}/issues/{number}");
    let labels = gh(&[&labels, "--jq", ".labels[].name"])?;
    ensure!(
        allowed(&broken, &labels),
        "merges are paused: main is failing (issue {}). Wait for the fix; the pull request \
         that fixes main takes the label {FIX:?}",
        broken.trim()
    );
    adr::free_numbers(number)?;
    let path = format!("repos/{{owner}}/{{repo}}/pulls/{number}/merge");
    gh(&["-X", "PUT", &path, "-f", "merge_method=squash"])?;
    eprintln!("merged pull request {number}");
    Ok(())
}

/// `cargo xtask main <status | red <reason> | green>`.
pub fn main_state(args: &[String]) -> Result<()> {
    let broken = open_issues()?;
    let numbers: Vec<&str> = broken.split_whitespace().collect();
    match args.first().map(String::as_str) {
        Some("status") if numbers.is_empty() => eprintln!("main is green"),
        Some("status") => eprintln!("main is failing: issue {}", broken.trim()),
        Some("red") if numbers.is_empty() => {
            let reason = args.get(1..).map(|r| r.join(" ")).unwrap_or_default();
            ensure!(!reason.is_empty(), "say what fails: main red <reason>");
            gh(&[
                "repos/{owner}/{repo}/issues",
                "-f",
                "title=main is failing: merges are paused",
                "-f",
                &format!("body={reason}"),
                "-f",
                &format!("labels[]={BROKEN}"),
            ])?;
            eprintln!("merges are paused");
        }
        Some("red") => eprintln!("merges are paused already: issue {}", broken.trim()),
        Some("green") => {
            for number in numbers {
                let path = format!("repos/{{owner}}/{{repo}}/issues/{number}");
                gh(&["-X", "PATCH", &path, "-f", "state=closed"])?;
            }
            eprintln!("merges are open");
        }
        _ => bail!("usage: cargo xtask main <status | red <reason> | green>"),
    }
    Ok(())
}

/// The numbers of the open issues that pause merges, one for each line.
fn open_issues() -> Result<String> {
    let path = format!("repos/{{owner}}/{{repo}}/issues?state=open&labels={BROKEN}");
    gh(&[&path, "--jq", ".[].number"])
}

fn allowed(broken: &str, labels: &str) -> bool {
    broken.trim().is_empty() || labels.lines().any(|l| l == FIX)
}

pub(super) fn gh(args: &[&str]) -> Result<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_green_main_takes_every_merge() {
        assert!(allowed("\n", ""));
    }

    #[test]
    fn a_failing_main_takes_only_the_fix() {
        assert!(!allowed("12\n", "docs\n"));
        assert!(allowed("12\n", "docs\nfixes-main\n"));
    }
}
