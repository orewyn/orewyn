//! A test that skips for a missing vanilla recording goes through
//! `recordings::skip`, which fails in the full check
//! ([ADR 0365](../../../docs/adr/0365-the-full-check-requires-every-recording.md)).
//! A bare message would let the test pass without comparing anything.

use std::fs;
use std::path::Path;

use anyhow::Result;

use super::lints::{members, read};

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
        } else if path.extension().is_some_and(|e| e == "rs") && skips_silently(&read_text(&path)?)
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

fn read_text(path: &Path) -> Result<String> {
    Ok(fs::read_to_string(path)?)
}

/// Whether a print in `source` says that something is skipped for a recording.
fn skips_silently(source: &str) -> bool {
    ["println!(", "eprintln!("].iter().any(|print| {
        source.split(print).skip(1).any(|rest| {
            let call = rest.split(");").next().unwrap_or(rest);
            call.contains("skipped") && (call.contains("reference") || call.contains("recording"))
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
        assert!(skips_silently("println!(\"skipped: no recording\");"));
        // The data of `extract-data` is a condition of the check itself, and a
        // count of skipped chunks is a report.
        assert!(!skips_silently("eprintln!(\"skipped: no data/vanilla\");"));
        assert!(!skips_silently(
            "eprintln!(\"{n} skipped for load order\"); // reference"
        ));
        assert!(!skips_silently(
            "recordings::skip(\"no reference chunks\");"
        ));
    }
}
