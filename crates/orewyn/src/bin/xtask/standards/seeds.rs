//! The full sweep runs the property tests on more than one seed, through the
//! filter of the nextest profile `seeds`
//! ([ADR-3262](../../../docs/adr/ADR-3262-tests-run-on-a-fixed-seed-and-print-how-to-run-again.md)).
//! A module of `tests/it` with property tests that the filter does not name would
//! run on one seed only.

use std::fs;
use std::path::Path;

use anyhow::Result;

use crate::files;
use crate::workspace::Member;

const CONFIG: &str = ".config/nextest.toml";

pub fn check(root: &Path, members: &[Member], problems: &mut Vec<String>) -> Result<()> {
    let config = super::read(&root.join(CONFIG))?;
    let filter = config
        .get("profile")
        .and_then(|p| p.get("seeds")?.get("default-filter")?.as_str())
        .unwrap_or_default();
    for member in members {
        let tests = root.join(&member.dir).join("tests/it");
        if !tests.exists() {
            continue;
        }
        for path in files::walk(&tests, &[])? {
            if path.extension().is_none_or(|e| e != "rs")
                || !fs::read_to_string(&path)?.contains("proptest!")
            {
                continue;
            }
            let module = path.strip_prefix(&tests)?.with_extension("");
            let names: Vec<_> = module
                .iter()
                .map(|n| n.to_string_lossy())
                .filter(|n| n != "mod")
                .collect();
            if !covers(filter, &member.name, &names) {
                problems.push(format!(
                    "{CONFIG}: the filter of the profile `seeds` does not run the property tests \
                     of `{}` in {}",
                    names.join("::"),
                    member.name
                ));
            }
        }
    }
    Ok(())
}

/// Whether `filter` names the module `names` of the integration tests of `package`,
/// or a module that holds it.
fn covers(filter: &str, package: &str, names: &[impl AsRef<str>]) -> bool {
    let mut module = String::new();
    names.iter().any(|name| {
        module.push_str(name.as_ref());
        module.push_str("::");
        filter.contains(&format!("binary_id({package}::it) & test(/^{module}/)"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_is_covered_by_its_own_clause_or_that_of_a_module_above_it() {
        let filter = "(binary_id(a::it) & test(/^world::/))";
        assert!(covers(filter, "a", &["world", "chunk"]));
        assert!(!covers(filter, "a", &["light"]));
        assert!(!covers(filter, "b", &["world"]));
    }
}
