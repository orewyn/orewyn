//! A small glob for `sources.toml`: `*` inside one name, `**` for any folders.

use std::fs;
use std::path::Path;

/// The files under `root` that match `pattern`, as paths relative to `root`, sorted.
pub fn expand(root: &Path, pattern: &str) -> Vec<String> {
    let mut all = Vec::new();
    walk(root, folder(pattern), &mut all);
    all.retain(|f| matches_path(pattern, f));
    all.sort();
    all
}

/// Whether the path, relative to the root, matches `pattern`, whether or not it exists.
pub fn matches_path(pattern: &str, path: &str) -> bool {
    matches(
        &pattern.split('/').collect::<Vec<_>>(),
        &path.split('/').collect::<Vec<_>>(),
    )
}

/// The folder that every match is in: walking only that one keeps the check
/// fast beside caches of a hundred thousand files.
fn folder(pattern: &str) -> &str {
    let literal = pattern.split_once('*').map_or(pattern, |(head, _)| head);
    literal.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn walk(root: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(root.join(rel)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if matches!(name.as_str(), "target" | ".git" | "node_modules") {
            continue;
        }
        if name == "Cargo.lock" {
            continue;
        }
        let path = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if entry.path().is_dir() {
            walk(root, &path, out);
        } else {
            out.push(path);
        }
    }
}

fn matches(pattern: &[&str], path: &[&str]) -> bool {
    match (pattern.split_first(), path.split_first()) {
        (None, None) => true,
        (Some((&"**", rest)), _) => (0..=path.len()).any(|n| matches(rest, &path[n..])),
        (Some((p, prest)), Some((f, frest))) => name_matches(p, f) && matches(prest, frest),
        _ => false,
    }
}

fn name_matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => {
            name.starts_with(head)
                && name.len() >= head.len() + tail.len()
                && (head.len()..=name.len() - tail.len()).any(|i| name_matches(tail, &name[i..]))
        }
    }
}
