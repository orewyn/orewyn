//! Gives the crate the commit that it is built from, as `OREWYN_COMMIT`, for `/version`
//! ([ADR-3187](../../docs/adr/ADR-3187-plugins-may-replace-the-version-command.md)).

use std::env;
use std::path::Path;
use std::process::Command;

/// What `git` answers in this checkout, if there is a `git` and a checkout.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then(|| text.trim().to_owned())
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // A build from a source archive has no checkout, and states its commit here.
    println!("cargo:rerun-if-env-changed=OREWYN_COMMIT");
    // The log grows with each commit and checkout. Cargo would run the script on every
    // build if the file were missing.
    let log = git(&["rev-parse", "--git-path", "logs/HEAD"]);
    if let Some(log) = log.filter(|log| Path::new(log).exists()) {
        println!("cargo:rerun-if-changed={log}");
    }
    let commit = env::var("OREWYN_COMMIT")
        .ok()
        .or_else(|| git(&["rev-parse", "--short=12", "HEAD"]))
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=OREWYN_COMMIT={commit}");
}
