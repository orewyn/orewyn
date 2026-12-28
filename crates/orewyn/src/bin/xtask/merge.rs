//! Merging pull requests through the merge queue of main
//! ([ADR-0775](../../docs/adr/ADR-0775-pull-requests-merge-through-a-merge-queue.md)).
//! The queue's run of the checks refuses what the merge once checked itself.

use std::process::Command;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};

/// The status, the id of the request and the message of an asynchronous merge.
const ANSWER: &str = r#"[.status, .details.uuid // "", .details.message // ""] | @tsv"#;

/// `cargo xtask merge <number>`: adds the pull request to the queue, or turns on
/// auto-merge when its checks have not passed yet.
pub(crate) fn run(args: &[String]) -> Result<()> {
    let number: u64 = args
        .first()
        .context("usage: cargo xtask merge <pull request number>")?
        .parse()
        .context("the pull request number is not a number")?;
    let path = format!("repos/{{owner}}/{{repo}}/pulls/{number}");
    if queue(&path)? {
        eprintln!("pull request {number} is in the merge queue");
    } else {
        auto_merge(number, &path)?;
        eprintln!("pull request {number} enters the merge queue when its checks pass");
    }
    Ok(())
}

/// Asks for the pull request at `path` to be queued, and waits for the answer.
fn queue(path: &str) -> Result<bool> {
    let merge = format!("{path}/merge-async");
    let action = "merge_action=merge_queue";
    let mut answer = gh(&["api", "-X", "PUT", &merge, "-f", action, "--jq", ANSWER])?;
    for _ in 0..60 {
        let mut fields = answer.trim_end().split('\t');
        let status = fields.next().unwrap_or_default();
        let id = fields.next().unwrap_or_default();
        let message = fields.next().unwrap_or_default();
        if status != "pending" {
            return queued(status, message);
        }
        thread::sleep(Duration::from_secs(1));
        answer = gh(&["api", &format!("{merge}/{id}"), "--jq", ANSWER])?;
    }
    bail!("GitHub did not say within a minute whether the pull request is queued")
}

/// Whether the answer says that the pull request is queued. `false` when only
/// its checks keep it out.
fn queued(status: &str, message: &str) -> Result<bool> {
    if matches!(status, "enqueued" | "merged") {
        return Ok(true);
    }
    ensure!(
        message.contains("Required status check"),
        "GitHub did not queue the pull request: {message}"
    );
    Ok(false)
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

fn gh(args: &[&str]) -> Result<String> {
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
    use super::queued;

    #[test]
    fn only_missing_checks_lead_to_auto_merge() {
        assert!(queued("enqueued", "").unwrap());
        let missing = r#"Pull request Required status check "Result" is expected."#;
        assert!(!queued("failed", missing).unwrap());
        assert!(queued("failed", "Pull request has merge conflicts").is_err());
    }
}
