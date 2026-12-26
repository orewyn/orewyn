//! The link speaks every version back to the last release, so `OLDEST` is never
//! above the `VERSION` of its tag
//! ([ADR-0498](../../../docs/adr/ADR-0498-the-link-speaks-back-to-the-last-release.md)).

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use semver::Version;

use super::git;

/// Reports an `OLDEST` that leaves out the version of the last release. A clone
/// that cannot tell whether there is one fails the `full` check and is warned
/// about in any other, so that a commit needs no network.
pub(super) fn check(root: &Path, full: bool, problems: &mut Vec<String>) -> Result<()> {
    let tags = output(root, &["tag", "--list"])?;
    if let Some(tag) = last_release(tags.lines()) {
        let oldest = stated(root, "OLDEST", None)?;
        let released = stated(root, "VERSION", Some(tag))?;
        if oldest > released {
            problems.push(format!(
                "OLDEST is {oldest}, above link version {released} of the last release, {tag}: \
                 lower it (after a newer release, `git fetch --tags` first)"
            ));
        }
        return Ok(());
    }
    // No release tag here: a repository without releases, or a clone without tags.
    match remote_release(root) {
        Ok(None) => {}
        Ok(Some(tag)) => problems.push(format!(
            "this clone lacks the release tags, such as {tag}: run `git fetch --tags`"
        )),
        Err(e) if full => problems.push(format!("cannot tell whether there is a release: {e:#}")),
        Err(e) => eprintln!("check: warning: OLDEST is not compared with a release: {e:#}"),
    }
    Ok(())
}

/// The tag of the highest version that is not a pre-release.
fn last_release<'a>(tags: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    tags.filter_map(|tag| {
        let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
        version.pre.is_empty().then_some((version, tag))
    })
    .max()
    .map(|(_, tag)| tag)
}

/// The last release that `origin` has, if there is an `origin`.
fn remote_release(root: &Path) -> Result<Option<String>> {
    if !output(root, &["remote"])?.lines().any(|r| r == "origin") {
        return Ok(None);
    }
    let refs = output(root, &["ls-remote", "--tags", "--refs", "origin"])?;
    let tags = refs.lines().filter_map(|l| l.split_once("refs/tags/"));
    Ok(last_release(tags.map(|(_, tag)| tag)).map(str::to_owned))
}

/// The link version that the sources state as `name`, wherever its file is: in
/// the working tree, or in those of `tag`.
fn stated(root: &Path, name: &str, tag: Option<&str>) -> Result<u16> {
    let pattern = format!("^pub const {name}: Version = Version([0-9]*);");
    let revision = tag.map(|tag| format!("refs/tags/{tag}"));
    let found = git(root)
        .args(["grep", "-h", "-e", &pattern])
        .args(&revision)
        .args(["--", "crates"])
        .output()
        .context("git grep")?;
    let line = String::from_utf8(found.stdout)?;
    let number = line
        .split_once("Version(")
        .and_then(|(_, rest)| rest.split_once(')'));
    let source = tag.unwrap_or("the working tree");
    let Some((number, _)) = number else {
        bail!("{source} states no link `{name}`");
    };
    number
        .parse()
        .with_context(|| format!("`{name}` of {source}"))
}

fn output(root: &Path, args: &[&str]) -> Result<String> {
    let out = git(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(args)
        .output()
        .context("running git")?;
    ensure!(
        out.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(String::from_utf8(out.stdout)?)
}

#[cfg(test)]
mod tests;
