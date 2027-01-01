//! Squash merging pull requests into main
//! ([ADR-3057](../../docs/adr/ADR-3057-pull-requests-merge-without-a-queue-and-main-runs-every-test.md)).

use std::process::Command;

use anyhow::{Context, Result, ensure};

/// What GitHub says about merging the pull request, and the commit it says it of.
const STATE: &str = r#"[.mergeable_state // "unknown", .head.sha] | @tsv"#;

/// `cargo xtask merge <number>`: merges the pull request, or turns on auto-merge
/// when its checks have not passed yet.
pub(crate) fn run(args: &[String]) -> Result<()> {
    let number: u64 = args
        .first()
        .context("usage: cargo xtask merge <pull request number>")?
        .parse()
        .context("the pull request number is not a number")?;
    let path = format!("repos/{{owner}}/{{repo}}/pulls/{number}");
    let answer = gh(&["api", &path, "--jq", STATE])?;
    let (state, head) = answer.trim_end().split_once('\t').unwrap_or_default();
    if passed(state) {
        // Only the commit that the state was said of, never a later push.
        let sha = format!("sha={head}");
        let merge = format!("{path}/merge");
        let method = "merge_method=squash";
        gh(&["api", "-X", "PUT", &merge, "-f", method, "-f", &sha])?;
        eprintln!("pull request {number} is merged");
    } else {
        auto_merge(number, &path)?;
        eprintln!("pull request {number} merges when its checks pass");
    }
    Ok(())
}

/// Whether the required checks passed, so that auto-merge has nothing to wait for.
/// A merge is asked for only then: GitHub lets someone who may bypass the ruleset
/// merge without them.
fn passed(state: &str) -> bool {
    matches!(state, "clean" | "unstable" | "has_hooks")
}

/// `gh pr merge` needs GraphQL, which the proxy of a Claude Code cloud session
/// refuses. That proxy has a path of its own for it.
fn auto_merge(number: u64, path: &str) -> Result<()> {
    let number = number.to_string();
    let Err(porcelain) = gh(&["pr", "merge", &number, "--auto", "--squash"]) else {
        return Ok(());
    };
    let proxy = format!("{path}/ccr/auto_merge");
    gh(&["api", "-X", "PUT", &proxy, "-f", "merge_method=squash"])
        .with_context(|| format!("auto-merge was not turned on. {porcelain:#}"))?;
    Ok(())
}

pub(crate) fn gh(args: &[&str]) -> Result<String> {
    let output = Command::new("gh")
        .args(args)
        .output()
        .context("running gh")?;
    ensure!(
        output.status.success(),
        "gh {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::passed;

    #[test]
    fn only_passed_checks_lead_to_a_merge() {
        assert!(passed("clean"));
        assert!(passed("unstable"));
        for state in ["blocked", "behind", "dirty", "draft", "unknown", ""] {
            assert!(!passed(state), "{state}");
        }
    }
}
