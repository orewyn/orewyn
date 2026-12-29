//! A test waits for what must happen, never for a fixed time, because a busy machine answers
//! later than any window
//! ([ADR-3032](../../../../../../docs/adr/ADR-3032-the-check-refuses-fixed-waits-in-tests.md)).
//!
//! [`functions`] finds the fixed waits that an assertion relies on. The ones that main had when the
//! rule came are in the files of `waits/old/`, by file and count. Each file there is the part
//! of one issue, so that two pull requests that shorten the list never touch the same file.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::sources::Source;

mod flow;
mod functions;
mod names;
#[cfg(test)]
mod tests;

/// The folder of the lists.
const OLD: &str = "crates/orewyn/src/bin/xtask/standards/waits/old";

/// How many fixed waits each file has or may have.
type Counts = BTreeMap<String, usize>;

/// Reports each file with more or fewer fixed waits than its list says, and each list that
/// grew since the branch left main.
pub(super) fn check(root: &Path, sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let mut listed = Counts::new();
    for list in lists(root)? {
        let text = fs::read_to_string(root.join(OLD).join(&list))?;
        read(&list, &text, &mut listed, problems);
    }
    let tests = |s: &&Source| s.path.starts_with("crates/") && s.path.contains("/tests/");
    let mut found = BTreeMap::new();
    for Source { path, text } in sources.iter().filter(tests) {
        let lines =
            functions::fixed_waits(path, text).with_context(|| format!("parsing {path}"))?;
        if !lines.is_empty() {
            found.insert(path.clone(), lines);
        }
    }
    compare(&found, &listed, problems);
    if let Some((base, main)) = on_main(root)? {
        let main = with_code_of_main(root, &base, main, &listed)?;
        grown(&main, &listed, |path| root.join(path).exists(), problems);
    }
    Ok(())
}

/// The names of the lists, sorted. There is no folder once the last one is gone.
fn lists(root: &Path) -> Result<Vec<String>> {
    let folder = root.join(OLD);
    let mut names = Vec::new();
    if folder.exists() {
        for entry in fs::read_dir(folder)? {
            names.push(entry?.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

/// Adds the lines `<path> <count>` of one list to `counts`.
fn read(list: &str, text: &str, counts: &mut Counts, problems: &mut Vec<String>) {
    for line in text.lines() {
        let entry = line.split_once(' ');
        let entry = entry.and_then(|(path, n)| Some((path, n.parse().ok().filter(|&n| n > 0)?)));
        let Some((path, count)) = entry else {
            problems.push(format!("{OLD}/{list}: `{line}` is not `<path> <count>`"));
            continue;
        };
        if counts.insert(path.to_owned(), count).is_some() {
            problems.push(format!("{OLD}/{list}: {path} is listed twice"));
        }
    }
}

fn compare(found: &BTreeMap<String, Vec<usize>>, listed: &Counts, problems: &mut Vec<String>) {
    for (path, lines) in found {
        let allowed = listed.get(path).copied().unwrap_or(0);
        if lines.len() > allowed {
            let at: Vec<String> = lines.iter().map(ToString::to_string).collect();
            problems.push(format!(
                "{path}: {} fixed waits before an assertion, at the lines {}, and {allowed} are \
                 allowed: wait until it comes (`until`, `others_until`, `Player::until`), or name \
                 what must not come (`nothing_for`, `stays`)",
                lines.len(),
                at.join(", ")
            ));
        }
    }
    for (path, count) in listed {
        let left = found.get(path).map_or(0, Vec::len);
        if left < *count {
            problems.push(format!(
                "{path}: {left} fixed waits are left and its list in {OLD}/ says {count}: lower \
                 it, or remove the line at 0"
            ));
        }
    }
}

/// `main`, with the count that the code of main has for each file that is listed with more
/// than main lists. Pull requests that merge at the same time can leave main with more waits
/// than its lists say, and the pull request that lists those adds none.
fn with_code_of_main(root: &Path, base: &str, mut main: Counts, listed: &Counts) -> Result<Counts> {
    for (path, count) in listed {
        let before = main.get(path).copied().unwrap_or(0);
        if *count <= before {
            continue;
        }
        let Some(text) = super::git_text(root, &["show", &format!("{base}:{path}")])? else {
            continue;
        };
        let there = functions::fixed_waits(path, &text)
            .with_context(|| format!("parsing {path} of main"))?
            .len();
        if there > before {
            main.insert(path.clone(), there);
        }
    }
    Ok(main)
}

/// The commit where the branch left `origin/main` and its lists, or `None` when main has none to compare
/// with.
fn on_main(root: &Path) -> Result<Option<(String, Counts)>> {
    let Some(base) = super::git_text(root, &["merge-base", "origin/main", "HEAD"])? else {
        return Ok(None);
    };
    let base = base.trim();
    let folder = format!("{OLD}/");
    let names = super::git_text(root, &["ls-tree", "--name-only", base, &folder])?;
    let mut counts = Counts::new();
    for path in names.unwrap_or_default().lines() {
        let text = super::git_text(root, &["show", &format!("{base}:{path}")])?;
        // What is wrong with a list of main is a problem of main.
        read(
            path,
            &text.unwrap_or_default(),
            &mut counts,
            &mut Vec::new(),
        );
    }
    Ok((!counts.is_empty()).then(|| (base.to_owned(), counts)))
}

/// Reports each count that is higher than on main. A file that moved takes its count along:
/// a new path may have as many as a path of main that is gone.
fn grown(
    main: &Counts,
    listed: &Counts,
    exists: impl Fn(&str) -> bool,
    problems: &mut Vec<String>,
) {
    let mut gone: Vec<usize> = main
        .iter()
        .filter(|(path, _)| !exists(path))
        .map(|(_, count)| *count)
        .collect();
    for (path, count) in listed {
        let before = main.get(path).copied();
        let moved = gone.iter().position(|n| before.is_none() && n >= count);
        if let Some(moved) = moved {
            gone.remove(moved);
        } else if *count > before.unwrap_or(0) {
            problems.push(format!(
                "{path}: the list of old fixed waits only gets shorter, and it has {count} where \
                 main has {}",
                before.unwrap_or(0)
            ));
        }
    }
}
