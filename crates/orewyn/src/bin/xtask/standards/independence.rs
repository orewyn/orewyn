//! orewyn never depends on Satchel, the utility library on top of the SDK
//! ([ADR i0552](../../../docs/adr/i0552-the-sdk-stands-without-satchel.md)).

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// This check has to spell what it refuses.
const EXEMPT: &str = "crates/orewyn/src/bin/xtask/standards/independence.rs";

/// Reports each manifest or lock file that names Satchel and each Rust file that uses it.
pub(super) fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let out = Command::new("git")
        .args(["ls-files", "-z", "*Cargo.toml", "*Cargo.lock", "*.rs"])
        .current_dir(root)
        .output()
        .context("git ls-files")?;
    ensure!(out.status.success(), "git ls-files failed");
    for path in String::from_utf8(out.stdout)?.split('\0') {
        if path.is_empty() || path == EXEMPT {
            continue;
        }
        // A file that was deleted and not yet staged holds nothing.
        let Ok(text) = fs::read_to_string(root.join(path)) else {
            continue;
        };
        if let Some(number) = first_use(path, &text) {
            problems.push(format!(
                "{path}:{number}: orewyn must not depend on Satchel"
            ));
        }
    }
    Ok(())
}

/// The first line of the file that depends on Satchel. A manifest or lock file may not name
/// it at all; Rust code may name it in text but not as a path.
fn first_use(path: &str, text: &str) -> Option<usize> {
    let needle = if Path::new(path).extension().is_some_and(|e| e == "rs") {
        "satchel::"
    } else {
        "satchel"
    };
    text.lines()
        .position(|line| line.contains(needle))
        .map(|at| at + 1)
}

#[cfg(test)]
mod tests {
    use super::first_use;

    #[test]
    fn a_dependency_is_found() {
        let lock = "[[package]]\nname = \"satchel\"\n";
        assert_eq!(first_use("test/plugins/Cargo.lock", lock), Some(2));
        assert_eq!(
            first_use("a/Cargo.toml", "satchel = { git = \"x\" }"),
            Some(1)
        );
        assert_eq!(
            first_use("a.rs", "use orewyn::satchel::geom::Vec3;"),
            Some(1)
        );
    }

    #[test]
    fn a_mention_in_rust_text_passes() {
        assert_eq!(
            first_use("a.rs", "//! Satchel builds on this; see satchel#36."),
            None
        );
    }
}
