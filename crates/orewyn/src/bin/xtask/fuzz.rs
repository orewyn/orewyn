//! `cargo xtask fuzz`: runs the fuzz targets of `test/fuzz/fuzz_targets/` in turn,
//! one job each, and fails if any target crashes or does not build. It needs a
//! nightly toolchain and `cargo install cargo-fuzz`.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::workspace_root;

/// Seconds for each target without `--seconds`.
const SECONDS: u32 = 60;

pub fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let all = targets(&root.join("test/fuzz/fuzz_targets"))?;
    let (seconds, chosen) = parse(args, &all)?;
    let mut failed = Vec::new();
    for (index, target) in chosen.iter().enumerate() {
        eprintln!(
            "fuzz: {target} ({} of {}, {seconds} s)",
            index + 1,
            chosen.len()
        );
        // `cargo` and not `env!("CARGO")`: only the rustup proxy knows `+nightly`.
        let status = Command::new("cargo")
            .current_dir(&root)
            .args([
                "+nightly",
                "fuzz",
                "run",
                "--fuzz-dir",
                "test/fuzz",
                target,
                "--",
            ])
            .arg(format!("-max_total_time={seconds}"))
            // Fails on one allocation over the limit: decoders must respect their length limits.
            .arg("-malloc_limit_mb=128")
            .status()
            .context("running cargo +nightly fuzz")?;
        if !status.success() {
            failed.push(target.as_str());
        }
    }
    ensure!(
        failed.is_empty(),
        "fuzz targets failed: {} (inputs are in test/fuzz/artifacts/)",
        failed.join(", ")
    );
    eprintln!("fuzz: {} targets passed", chosen.len());
    Ok(())
}

/// The target names: every `.rs` file of the folder, sorted.
fn targets(folder: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder).with_context(|| folder.display().to_string())? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "rs") {
            names.extend(path.file_stem().and_then(|s| s.to_str()).map(String::from));
        }
    }
    names.sort();
    Ok(names)
}

/// The seconds for each target and the targets to run (all of them if none is named).
fn parse(args: &[String], all: &[String]) -> Result<(u32, Vec<String>)> {
    let mut seconds = SECONDS;
    let mut chosen = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--seconds" {
            let value = args.next().context("--seconds needs a number")?;
            seconds = value.parse().context("--seconds needs a number")?;
            // libFuzzer reads 0 as no limit.
            ensure!(seconds > 0, "--seconds must be at least 1");
        } else if all.contains(arg) {
            chosen.push(arg.clone());
        } else {
            bail!("unknown fuzz target {arg:?}; targets: {}", all.join(", "));
        }
    }
    if chosen.is_empty() {
        chosen = all.to_vec();
    }
    Ok((seconds, chosen))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn arguments_choose_the_time_and_the_targets() {
        let all = strings(&["a", "b"]);
        assert_eq!(parse(&[], &all).ok(), Some((SECONDS, all.clone())));
        let args = strings(&["--seconds", "5", "b"]);
        assert_eq!(parse(&args, &all).ok(), Some((5, strings(&["b"]))));
        for bad in [&["c"][..], &["--seconds"], &["--seconds", "0"]] {
            assert!(parse(&strings(bad), &all).is_err(), "{bad:?}");
        }
    }
}
