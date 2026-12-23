//! A test that skips for a missing vanilla recording goes through
//! `recordings::skip`, which fails in the full check
//! ([ADR 0365](../../../docs/adr/0365-the-full-check-requires-every-recording.md)).
//! A bare message would let the test pass without comparing anything.

use std::fs;
use std::path::Path;

use anyhow::Result;

use super::lints::{members, read};

/// The one file that may print a skip.
const HELPER: &str = "tests/it/common/recordings.rs";

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let workspace = read(&root.join("Cargo.toml"))?;
    for member in members(&workspace)? {
        scan(root, &root.join(member).join("tests"), problems)?;
    }
    Ok(())
}

fn scan(root: &Path, dir: &Path, problems: &mut Vec<String>) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            scan(root, &path, problems)?;
        } else if path.extension().is_some_and(|e| e == "rs")
            && !path.ends_with(HELPER)
            && skips_silently(&fs::read_to_string(&path)?)
        {
            let file = path.strip_prefix(root).unwrap_or(&path);
            problems.push(format!(
                "{} prints that it skips for a missing recording; call `recordings::skip`, \
                 which fails the full check",
                file.display()
            ));
        }
    }
    Ok(())
}

/// Whether `source` prints that it skips for anything but the data of `extract-data`,
/// which the check itself requires.
fn skips_silently(source: &str) -> bool {
    ["println!(", "eprintln!("].iter().any(|print| {
        source.split(print).skip(1).any(|rest| {
            let call = rest.split(");").next().unwrap_or(rest).trim_start();
            call.starts_with("\"skipped") && !call.contains("cargo xtask extract-data")
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_printed_skip_for_a_recording_is_a_problem() {
        let skip = "eprintln!(\n    \"skipped: no {name} features reference\"\n);";
        assert!(skips_silently(skip));
        assert!(skips_silently("println!(\"skipped: {how}\");"));
        // A count of skipped chunks is a report.
        assert!(!skips_silently(
            "eprintln!(\"skipped: no data (run `cargo xtask extract-data`)\");"
        ));
        assert!(!skips_silently(
            "eprintln!(\"{n} skipped for load order\");"
        ));
        assert!(!skips_silently(
            "recordings::skip(\"no reference chunks\");"
        ));
    }
}
