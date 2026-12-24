//! The layering of modules inside one crate.
//!
//! A module that used to be a crate keeps the dependencies it had: the paths it
//! names under `crate::` are its own and those of the siblings that
//! `rules::MODULES` allows ([ADR 0222](../../../docs/adr/0222-fewer-crates.md)).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::rules::{MODULES, PRIVATE_MODULES};

/// Errors for every module that names a sibling it may not use.
pub fn errors(root: &Path) -> Result<Vec<String>> {
    let mut errors = Vec::new();
    for (krate, modules) in MODULES {
        let src = root.join("crates").join(krate).join("src");
        for (module, allowed) in modules {
            for file in module_files(&src, module)? {
                let text = read(&file)?;
                // `super` in the root file of a module is the crate root.
                let is_root = file.parent() == Some(&src)
                    || file.ends_with("mod.rs") && {
                        file.parent().and_then(Path::parent) == Some(&src)
                    };
                for used in used_modules(&text, is_root) {
                    if used != *module && !allowed.contains(&used.as_str()) {
                        errors.push(format!(
                            "{}: the module {module} of {krate} must not use crate::{used}",
                            file.display()
                        ));
                    }
                }
            }
        }
    }
    for (krate, module, users) in PRIVATE_MODULES {
        let src = root.join("crates").join(krate).join("src");
        let inside = src.join(module);
        for file in rust_files(&src)? {
            let exempt = users.iter().any(|u| file == src.join(u));
            if exempt || file.starts_with(&inside) {
                continue;
            }
            if used_modules(&read(&file)?, true).contains(&(*module).to_owned()) {
                errors.push(format!(
                    "{}: only the module {module} of {krate} may use crate::{module}",
                    file.display()
                ));
            }
        }
    }
    Ok(errors)
}

/// The first path segment after each `crate::`, and after each `super::` when
/// `super_is_root` says that the file sits right under the crate root.
///
/// ponytail: a chain of `super::super::` out of a nested file is not followed.
/// Upgrade path: resolve paths with `syn` if such a chain ever appears.
fn used_modules(text: &str, super_is_root: bool) -> Vec<String> {
    let mut out = Vec::new();
    let prefixes: &[&str] = if super_is_root {
        &["crate::", "super::"]
    } else {
        &["crate::"]
    };
    for prefix in prefixes {
        for (at, _) in text.match_indices(prefix) {
            let before = text[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':') {
                continue;
            }
            let name: String = text[at + prefix.len()..]
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
                .collect();
            if !name.is_empty() && name != "super" && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// The files of the module `name`: `name.rs`, or everything under `name/`.
fn module_files(src: &Path, name: &str) -> Result<Vec<PathBuf>> {
    let file = src.join(format!("{name}.rs"));
    let mut files = if file.exists() {
        vec![file]
    } else {
        Vec::new()
    };
    let dir = src.join(name);
    if dir.is_dir() {
        files.extend(rust_files(&dir)?);
    }
    Ok(files)
}

fn rust_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let path = entry?.path();
        if path.is_dir() {
            out.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

fn read(file: &Path) -> Result<String> {
    fs::read_to_string(file).with_context(|| file.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::used_modules;

    #[test]
    fn a_path_under_crate_names_the_module_it_uses() {
        let text = "use crate::worldgen::random::RandomSource;\npub(crate) fn f() {}\n\
                    fn g() { crate::loot::roll(); $crate::worldgen::x!(); }";
        assert_eq!(used_modules(text, false), ["worldgen", "loot"]);
    }

    #[test]
    fn super_counts_only_in_the_root_file_of_a_module() {
        let text = "use super::light::Grid;\nuse super::super::x;";
        assert_eq!(used_modules(text, true), ["light"]);
        assert!(used_modules(text, false).is_empty());
    }

    #[test]
    fn a_longer_name_that_ends_in_crate_is_not_a_path() {
        assert!(used_modules("mycrate::auth::x", true).is_empty());
    }

    #[test]
    fn the_rules_hold_for_this_workspace() {
        let errors = super::errors(&crate::workspace_root()).unwrap_or_default();
        assert!(errors.is_empty(), "{errors:#?}");
    }
}
