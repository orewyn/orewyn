//! orewyn is standalone: it never depends on Satchel, the utility library on top
//! of the SDK ([ADR i0552](../../../docs/adr/i0552-the-sdk-stands-without-satchel.md)),
//! and names no product built on it
//! ([ADR i1524](../../../docs/adr/i1524-orewyn-is-standalone.md)).

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// This check has to spell what it refuses.
const EXEMPT: &str = "crates/orewyn/src/bin/xtask/standards/independence.rs";

/// The names, old and new, of the products built on orewyn that live elsewhere.
const PRODUCTS: [&str; 2] = ["assay", "reeve"];

/// Reports each manifest or lock file that names Satchel, each Rust file that uses it
/// and each tracked file or path that names a product.
pub(super) fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .context("git ls-files")?;
    ensure!(out.status.success(), "git ls-files failed");
    for path in String::from_utf8(out.stdout)?.split('\0') {
        if path.is_empty() || path == EXEMPT {
            continue;
        }
        if names_product(path) {
            problems.push(format!("{path}: the path names a product built on orewyn"));
        }
        // A file that was deleted and not yet staged holds nothing.
        let Ok(text) = fs::read_to_string(root.join(path)) else {
            continue;
        };
        for (at, _) in text.lines().enumerate().filter(|(_, l)| names_product(l)) {
            let number = at + 1;
            problems.push(format!(
                "{path}:{number}: orewyn must not name a product built on it"
            ));
        }
        if let Some(number) = first_use(path, &text) {
            problems.push(format!(
                "{path}:{number}: orewyn must not depend on Satchel"
            ));
        }
    }
    Ok(())
}

/// Whether `line` holds the name of a product as a word of its own.
fn names_product(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| PRODUCTS.iter().any(|p| word.eq_ignore_ascii_case(p)))
}

/// The first line of the file that depends on Satchel. A manifest or lock file may not name
/// it at all; Rust code may name it in text but not as a path.
fn first_use(path: &str, text: &str) -> Option<usize> {
    let file = Path::new(path);
    let needle = if file.extension().is_some_and(|e| e == "rs") {
        "satchel::"
    } else if file
        .file_name()
        .is_some_and(|n| n == "Cargo.toml" || n == "Cargo.lock")
    {
        "satchel"
    } else {
        return None;
    };
    text.lines()
        .position(|line| line.contains(needle))
        .map(|at| at + 1)
}

#[cfg(test)]
mod tests {
    use super::{first_use, names_product};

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

    #[test]
    fn a_product_name_is_found_as_a_word() {
        assert!(names_product("see [Assay](x)"));
        assert!(names_product("plugins/orewyn.reeve/config.toml"));
        assert!(!names_product("an essay on reeves and assayers"));
    }
}
