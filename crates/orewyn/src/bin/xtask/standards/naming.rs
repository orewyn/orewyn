//! The project's name is orewyn, in lower case everywhere
//! ([ADR 0490](../../../docs/adr/0490-rename-the-project-to-orewyn.md)).

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// The record of the rename and this check, which have to spell what is refused.
const EXEMPT: [&str; 2] = [
    "docs/adr/0490-rename-the-project-to-orewyn.md",
    "crates/orewyn/src/bin/xtask/standards/naming.rs",
];

/// Reports each tracked file or path that holds the old name, or "orewyn"
/// with a capital outside an identifier.
pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .context("git ls-files")?;
    ensure!(out.status.success(), "git ls-files failed");
    for path in String::from_utf8(out.stdout)?.split('\0') {
        if path.is_empty() || EXEMPT.contains(&path) {
            continue;
        }
        if let Some(what) = wrong_name(path) {
            problems.push(format!("{path}: the path holds {what}"));
        }
        // Binary files and links to folders are not text.
        let Ok(text) = fs::read_to_string(root.join(path)) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            if let Some(what) = wrong_name(line) {
                problems.push(format!("{path}:{}: holds {what}", number + 1));
            }
        }
    }
    Ok(())
}

/// What is wrong with the way `line` writes the name, if anything.
fn wrong_name(line: &str) -> Option<&'static str> {
    let old = "loam";
    let lower = line.to_ascii_lowercase();
    if lower.contains(old) {
        return Some("the old name");
    }
    let capital = |word: &str| {
        line.match_indices(word).any(|(at, _)| {
            let (before, after) = line.split_at(at);
            let next = after[word.len()..].chars().next();
            let identifier = next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            // An enum variant: `Side::Orewyn`, or `Orewyn,` on its own line.
            let variant = before.ends_with("::") || line.trim() == format!("{word},");
            !identifier && !variant
        })
    };
    (capital("Orewyn") || capital("OREWYN")).then_some("a capitalised \"orewyn\"")
}

#[cfg(test)]
mod tests {
    use super::wrong_name;

    #[test]
    fn accepts_the_name_and_its_identifiers() {
        for line in [
            "orewyn is a platform.",
            "struct OrewynExports;",
            "Side::Orewyn => row.orewyn.push(value),",
            "    Orewyn,",
            "OREWYN_PACKAGE=x",
            "git clone https://github.com/orewyn/orewyn.git",
        ] {
            assert_eq!(wrong_name(line), None, "{line}");
        }
    }

    #[test]
    fn refuses_capitals_and_the_old_name() {
        let old = "Loam";
        for line in [
            "Orewyn is a platform.",
            "# OREWYN",
            old,
            "use orewyn; // Orewyn's",
        ] {
            assert!(wrong_name(line).is_some(), "{line}");
        }
    }
}
