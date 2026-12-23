//! ADR files are named `NNNN-title.md` and no two share a number. The file
//! to copy, `.TEMPLATE.md`, is not an ADR.
//!
//! Threads that work at the same time each take "the next number"; without
//! this check two decisions end up as the same `ADR NNNN`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::Result;

/// The file that a new ADR starts from.
const TEMPLATE: &str = ".TEMPLATE.md";

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let mut names = Vec::new();
    for entry in fs::read_dir(root.join("docs/adr"))? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.retain(|name| name != TEMPLATE);
    names.sort();
    problems.extend(name_problems(&names));
    Ok(())
}

/// The problems in a sorted list of file names.
fn name_problems(names: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut by_number: BTreeMap<&str, &str> = BTreeMap::new();
    for name in names {
        let Some(number) = number_of(name) else {
            problems.push(format!(
                "docs/adr/{name}: name it NNNN-title.md, in lower case with hyphens"
            ));
            continue;
        };
        if let Some(first) = by_number.insert(number, name) {
            problems.push(format!(
                "docs/adr/{name}: {number} is taken by {first}; take the next free number"
            ));
        }
    }
    problems
}

/// The four digits of a well-formed ADR file name.
fn number_of(name: &str) -> Option<&str> {
    let (number, rest) = name.split_once('-')?;
    let title = rest.strip_suffix(".md")?;
    let digits = number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit());
    let kebab = !title.is_empty()
        && title
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'));
    (digits && kebab).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(names: &[&str]) -> Vec<String> {
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        name_problems(&names)
    }

    #[test]
    fn distinct_numbers_pass() {
        assert!(problems(&["0001-a.md", "0002-b-0.1.0.md"]).is_empty());
    }

    #[test]
    fn a_number_used_twice_is_a_problem() {
        let found = problems(&["0119-biomes.md", "0119-host-blocks.md"]);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("0119-biomes.md"), "{found:?}");
    }

    #[test]
    fn a_badly_named_file_is_a_problem() {
        assert_eq!(
            problems(&["notes.md", "12-short.md", "0003-Upper.md"]).len(),
            3
        );
    }
}
