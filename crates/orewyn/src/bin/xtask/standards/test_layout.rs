//! Each crate links its integration tests into one binary, `tests/it/`.
//!
//! Every file at the top of `tests/` is a program of its own, linked with all of
//! its dependencies, which costs build time and disk. And a file in `tests/it/`
//! that no `mod` names is never compiled, so its tests would be lost without a
//! word.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

/// The files that need a program of their own, as `(folder, file)`.
const OWN_BINARY: [(&str, &str); 8] = [
    // Counts allocations with its own global allocator.
    ("crates/orewyn-kernel/", "events_alloc.rs"),
    // Counts allocations with its own global allocator.
    ("crates/orewyn-kernel/", "statistics_alloc.rs"),
    // Counts allocations with its own global allocator.
    ("crates/orewyn/", "memory_cost.rs"),
    // Counts allocations with its own global allocator.
    ("crates/orewyn-behaviour/", "item_defaults_alloc.rs"),
    // Counts allocations with its own global allocator.
    ("crates/orewyn-anvil/", "save_alloc.rs"),
    // Counts allocations with its own global allocator.
    ("crates/orewyn-net/", "compression_alloc.rs"),
    // Counts allocations with its own global allocator.
    ("crates/orewyn-storage/", "shared_alloc.rs"),
    // trybuild.
    ("crates/orewyn-sdk/", "compile_fail.rs"),
];

/// The tests of the member in `dir`, whose `tests/` folder is `tests`.
pub(super) fn check(dir: &str, tests: &Path, problems: &mut Vec<String>) -> Result<()> {
    for name in entries(tests)? {
        if is_rust(&name) && !OWN_BINARY.contains(&(dir, name.as_str())) {
            problems.push(format!(
                "{dir}tests/{name} is a test program of its own; move it to tests/it/ and add \
                 its `mod` to tests/it/main.rs"
            ));
        }
    }
    undeclared(&tests.join("it"), dir, problems)
}

/// Every file and folder of `tests/it/` is a module of `main.rs`, or a folder
/// that one of its files names in a `#[path]`.
fn undeclared(it: &Path, dir: &str, problems: &mut Vec<String>) -> Result<()> {
    let names = entries(it)?;
    if names.is_empty() {
        return Ok(());
    }
    let main = fs::read_to_string(it.join("main.rs"))
        .with_context(|| format!("{dir}tests/it has no main.rs"))?;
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
                "{dir}tests/it/{name} is not compiled: add its `mod` to tests/it/main.rs"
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
        let result = undeclared(&dir, "crates/a/", &mut problems);
        fs::remove_dir_all(&dir).unwrap_or_default();
        assert!(result.is_ok());
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("forgotten.rs"), "{problems:?}");
        assert!(problems[1].contains("lost"), "{problems:?}");
    }
}
