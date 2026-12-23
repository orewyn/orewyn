//! Each crate links its integration tests into one binary, `tests/it/`.
//!
//! Every file at the top of `tests/` is a program of its own, linked with all of
//! its dependencies: the server crate had 79, which was most of the time and of
//! the 50 GB that the check needed
//! ([ADR 0282](../../../docs/adr/0282-the-check-runs-its-tests-with-nextest.md)).
//! And a file in `tests/it/` that no `mod` names is never compiled, so its
//! tests would be lost without a word.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::lints::{members, read};

/// The files that need a program of their own, as `(crate, file)`.
const OWN_BINARY: [(&str, &str); 3] = [
    // Each counts allocations with its own global allocator.
    ("crates/orewyn", "memory_cost.rs"),
    ("crates/orewyn-net", "compression_alloc.rs"),
    // trybuild.
    ("crates/orewyn-sdk", "compile_fail.rs"),
];

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let workspace = read(&root.join("Cargo.toml"))?;
    for member in members(&workspace)? {
        let tests = root.join(member).join("tests");
        for name in entries(&tests)? {
            if is_rust(&name) && !OWN_BINARY.contains(&(member, name.as_str())) {
                problems.push(format!(
                    "{member}/tests/{name} is a test program of its own; move it to \
                     tests/it/ and add its `mod` to tests/it/main.rs"
                ));
            }
        }
        undeclared(&tests.join("it"), member, problems)?;
    }
    Ok(())
}

/// Every file and folder of `tests/it/` is a module of `main.rs`, or a folder
/// that one of its files names in a `#[path]`.
fn undeclared(it: &Path, member: &str, problems: &mut Vec<String>) -> Result<()> {
    let names = entries(it)?;
    if names.is_empty() {
        return Ok(());
    }
    let main = fs::read_to_string(it.join("main.rs"))
        .with_context(|| format!("{member}/tests/it has no main.rs"))?;
    let mut all = main.clone();
    for name in names.iter().filter(|n| is_rust(n)) {
        all.push_str(&fs::read_to_string(it.join(name))?);
    }
    for name in names.iter().filter(|n| *n != "main.rs") {
        let module = name.strip_suffix(".rs");
        if module.is_none() && !it.join(name).is_dir() {
            continue;
        }
        if !declares(&main, module.unwrap_or(name)) && !all.contains(&format!("\"{name}/")) {
            problems.push(format!(
                "{member}/tests/it/{name} is not compiled: add its `mod` to tests/it/main.rs"
            ));
        }
    }
    Ok(())
}

fn is_rust(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e == "rs")
}

fn declares(main: &str, module: &str) -> bool {
    let line = format!("mod {module};");
    main.lines().any(|l| l.trim().ends_with(&line))
}

/// The names in `dir`, sorted; none when there is no such folder.
fn entries(dir: &Path) -> Result<Vec<String>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_no_mod_names_is_a_problem() {
        let dir = std::env::temp_dir().join(format!("orewyn-layout-{}", std::process::id()));
        fs::create_dir_all(dir.join("helpers")).unwrap_or_default();
        fs::create_dir_all(dir.join("lost")).unwrap_or_default();
        fs::write(dir.join("main.rs"), "mod a;\n").unwrap_or_default();
        fs::write(dir.join("a.rs"), "#[path = \"helpers/x.rs\"]\nmod x;\n").unwrap_or_default();
        fs::write(dir.join("forgotten.rs"), "").unwrap_or_default();
        let mut problems = Vec::new();
        let result = undeclared(&dir, "crates/a", &mut problems);
        fs::remove_dir_all(&dir).unwrap_or_default();
        assert!(result.is_ok());
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("forgotten.rs"), "{problems:?}");
        assert!(problems[1].contains("lost"), "{problems:?}");
    }
}
