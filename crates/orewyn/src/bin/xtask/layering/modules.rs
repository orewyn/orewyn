//! The direction of the dependencies between the modules of `orewyn`, read from
//! their source.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::paths::used_paths;
use super::rules::{DETERMINISTIC, MODULES, NONDETERMINISTIC, SPLIT};
use crate::files;

/// Errors for every file that names a module or call that its module may not.
pub fn errors(root: &Path) -> Result<Vec<String>> {
    let mut errors = source_errors(&root.join("crates/orewyn/src"), None)?;
    for (src, module) in SPLIT {
        errors.extend(source_errors(&root.join(src), Some(module))?);
    }
    Ok(errors)
}

/// The errors of the files under `src`, which are the module `inside` of
/// `orewyn`, or all of it.
fn source_errors(src: &Path, inside: Option<&str>) -> Result<Vec<String>> {
    let mut errors = Vec::new();
    for file in rust_files(src)? {
        let relative = file.strip_prefix(src)?;
        if relative.starts_with("bin") || is_test(relative) {
            continue;
        }
        let mut at: Vec<String> = inside.into_iter().flat_map(parts).collect();
        at.extend(segments(relative).into_iter().filter(|part| part != "lib"));
        let Some(module) = owner(&at) else {
            continue;
        };
        let text = fs::read_to_string(&file).with_context(|| file.display().to_string())?;
        let found = module_errors(module, &at, &text);
        errors.extend(
            found
                .into_iter()
                .map(|e| format!("{}: {e}", file.display())),
        );
    }
    Ok(errors)
}

/// What is wrong with the file at `at`, which belongs to `module`.
fn module_errors(module: &str, at: &[String], text: &str) -> Vec<String> {
    let allowed = MODULES
        .iter()
        .find(|(name, _)| *name == module)
        .map_or(&[][..], |rule| rule.1);
    let mut errors: Vec<String> = used_paths(text, at)
        .iter()
        .filter_map(|path| used_module(path, at))
        .filter(|used| *used != module && !allowed.contains(used))
        .map(|used| format!("the module {module} must not use crate::{used}"))
        .collect();
    errors.sort();
    errors.dedup();
    if DETERMINISTIC.contains(&module) {
        errors.extend(clock_errors(text));
    }
    errors
}

/// The calls that would make a replay differ, outside the sanctioned places.
fn clock_errors(text: &str) -> Vec<String> {
    // Tokio's clock is for timeouts of real I/O, which a replay does not run.
    let tokio_clock = text
        .lines()
        .any(|l| l.starts_with("use tokio::time::") && l.contains("Instant"));
    let lines: Vec<&str> = text.lines().collect();
    let mut errors = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let comment = line.trim_start().starts_with("//");
        let sanctioned = lines[i.saturating_sub(8)..i]
            .iter()
            .any(|l| l.contains("disallowed_methods"));
        for call in NONDETERMINISTIC {
            let tokio = tokio_clock && call == "Instant::now(";
            if !comment && !sanctioned && !tokio && line.contains(call) {
                errors.push(format!("line {}: a replay would differ: {call})", i + 1));
            }
        }
    }
    errors
}

/// The module that `path` names in a file at `at`. A crate of [`SPLIT`] may also
/// name its own modules from its root, as `crate::auth`.
fn used_module(path: &[String], at: &[String]) -> Option<&'static str> {
    owner(path).or_else(|| {
        let (_, inside) = SPLIT.iter().find(|(_, m)| {
            let module: Vec<String> = parts(m).collect();
            at.starts_with(&module)
        })?;
        let mut full: Vec<String> = parts(inside).collect();
        full.extend_from_slice(path);
        owner(&full)
    })
}

/// The segments of a module path written as `a::b`.
fn parts(module: &str) -> impl Iterator<Item = String> + '_ {
    module.split("::").map(str::to_owned)
}

/// The rule that a module path falls under: the longest one that starts it.
fn owner(path: &[String]) -> Option<&'static str> {
    MODULES
        .iter()
        .map(|rule| rule.0)
        .filter(|name| {
            let parts: Vec<&str> = name.split("::").collect();
            path.len() >= parts.len() && path.iter().zip(&parts).all(|(a, b)| a == b)
        })
        .max_by_key(|name| name.len())
}

/// The module path of a source file: `a/b.rs` and `a/b/mod.rs` are `a::b`.
fn segments(file: &Path) -> Vec<String> {
    file.with_extension("")
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .filter(|part| part != "mod")
        .collect()
}

/// Unit tests may use what the code under test may not.
fn is_test(file: &Path) -> bool {
    segments(file)
        .iter()
        .any(|part| part == "tests" || part.ends_with("_tests"))
}

fn rust_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = files::walk(dir, &[]).with_context(|| dir.display().to_string())?;
    out.retain(|path| path.extension().is_some_and(|e| e == "rs"));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{errors, module_errors};

    #[test]
    fn a_module_uses_only_what_its_rule_allows() {
        let at = ["vanilla".to_owned(), "light".to_owned()];
        let text = "use crate::vanilla::light::Grid;\nuse crate::kernel::tick::State;";
        assert_eq!(
            module_errors("vanilla::light", &at, text),
            ["the module vanilla::light must not use crate::kernel"]
        );
    }

    #[test]
    fn a_split_crate_keeps_the_rules_of_its_modules() {
        let at = ["net".to_owned(), "frame".to_owned()];
        for text in ["use crate::auth::offline_uuid;", "use crate::net::auth::x;"] {
            assert_eq!(
                module_errors("net", &at, text),
                ["the module net must not use crate::net::auth"]
            );
        }
    }

    #[test]
    fn a_split_crate_below_a_module_keeps_its_rules() {
        let at = ["plugin".to_owned(), "host".to_owned(), "cache".to_owned()];
        assert!(module_errors("plugin::host", &at, "use crate::cache::Cache;").is_empty());
        assert_eq!(
            module_errors("plugin::host", &at, "Instant::now()").len(),
            1
        );
    }

    #[test]
    fn a_clock_read_in_the_kernel_is_refused_unless_it_is_allowed() {
        let at = ["kernel".to_owned()];
        assert_eq!(module_errors("kernel", &at, "Instant::now()").len(), 1);
        let allowed = "#[allow(clippy::disallowed_methods, reason = \"r\")]\nInstant::now()";
        assert!(module_errors("kernel", &at, allowed).is_empty());
    }

    #[test]
    fn the_rules_hold_for_this_workspace() {
        let found = errors(&crate::workspace_root()).unwrap_or_default();
        assert!(found.is_empty(), "{found:#?}");
    }
}
