//! An ADR is `ADR-NNNN-title.md`, and no two share a number. [`origin`] says
//! which number a new one takes. Each repository numbers its own.
//! `.TEMPLATE.md` and `README.md` are not ADRs.
//!
//! An ADR on main never changes ([the ADR rules](../../../docs/adr/README.md)):
//! once main has `README.md`, editing, renaming or deleting one is refused. A
//! record whose number main has twice may be renumbered, and nothing else.
//!
//! "Main" means `docs/adr/` as it was where the branch left `origin/main`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::Result;

mod origin;

/// The files of `docs/adr/` that are not ADRs.
const NOT_ADRS: [&str; 2] = [".TEMPLATE.md", README];
/// The rules of the ADRs. A main that has it has frozen its ADRs.
const README: &str = "README.md";

pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    let mut names = Vec::new();
    for entry in fs::read_dir(root.join("docs/adr"))? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.retain(|name| !NOT_ADRS.contains(&name.as_str()));
    let main = on_main(root)?;
    if let Some((base, main)) = &main
        && main.contains(README)
    {
        let diff = [
            "diff",
            "--name-status",
            "--no-renames",
            base,
            "--",
            "docs/adr/",
        ];
        let changed = git(root, &diff)?.unwrap_or_default();
        let renumbered = renumbered(root, base, main, &names)?;
        problems.extend(frozen_problems(&changed, &renumbered));
    }
    let main = main.as_ref().map(|(_, main)| main);
    if let Some(main) = main {
        origin::check(names.iter().filter(|name| !main.contains(*name)), problems)?;
    }
    problems.extend(name_problems(names, main));
    Ok(())
}

/// The commit where the branch left `origin/main` and the ADR file names
/// there, or `None` when there is no `origin/main` to compare with.
fn on_main(root: &Path) -> Result<Option<(String, BTreeSet<String>)>> {
    let Some(base) = git(root, &["merge-base", "origin/main", "HEAD"])? else {
        return Ok(None);
    };
    let base = base.trim().to_owned();
    let tree = git(root, &["ls-tree", "--name-only", &base, "docs/adr/"])?;
    Ok(tree.map(|paths| {
        let names = paths
            .lines()
            .filter_map(|path| path.strip_prefix("docs/adr/"))
            .map(str::to_owned)
            .collect();
        (base, names)
    }))
}

/// What git prints, or `None` when it fails.
fn git(root: &Path, args: &[&str]) -> Result<Option<String>> {
    let output = super::git(root).args(args).output()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(output.status.success().then_some(text))
}

/// The records of main that had a number twice and now have a free one, with
/// the same text.
fn renumbered(
    root: &Path,
    base: &str,
    main: &BTreeSet<String>,
    names: &[String],
) -> Result<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    for (old, new) in renames(main, names) {
        let before = git(root, &["show", &format!("{base}:docs/adr/{old}")])?;
        let after = fs::read_to_string(root.join("docs/adr").join(new))?;
        if before.is_some_and(|text| same_but_number(&text, &after, old, new)) {
            found.insert(old.to_owned());
        }
    }
    Ok(found)
}

/// Each record of main whose number main has twice, with the new file of the
/// same title.
fn renames<'a>(main: &'a BTreeSet<String>, names: &'a [String]) -> Vec<(&'a str, &'a str)> {
    let clashes = |old: &str| {
        let number = parse(old);
        number.is_some() && main.iter().filter(|other| parse(other) == number).count() > 1
    };
    main.iter()
        .filter(|old| clashes(old) && !names.contains(old))
        .filter_map(|old| {
            let new = names
                .iter()
                .find(|new| !main.contains(*new) && title(new) == title(old))?;
            Some((old.as_str(), new.as_str()))
        })
        .collect()
}

/// Whether `after` is `before` with only the number in the heading changed.
fn same_but_number(before: &str, after: &str, old: &str, new: &str) -> bool {
    match (cut(old), cut(new)) {
        (Some((old, _)), Some((new, _))) => before.replacen(old, new, 1) == after,
        _ => false,
    }
}

/// `ADR-NNNN-title.md` as `ADR-NNNN` and `-title.md`.
fn cut(name: &str) -> Option<(&str, &str)> {
    let (at, _) = name.match_indices('-').nth(1)?;
    name.split_at_checked(at)
}

fn title(name: &str) -> Option<&str> {
    cut(name).map(|(_, title)| title)
}

/// The ADRs that `git diff --name-status` shows as changed or gone, apart from
/// the `renumbered` ones.
fn frozen_problems(diff: &str, renumbered: &BTreeSet<String>) -> Vec<String> {
    diff.lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(status, path)| {
            let name = path.strip_prefix("docs/adr/");
            *status != "A"
                && name.is_some_and(|name| parse(name).is_some() && !renumbered.contains(name))
        })
        .map(|(_, path)| {
            format!("{path}: an ADR on main never changes; write a new one (docs/adr/README.md)")
        })
        .collect()
}

/// The problems of the file names, given the names that main has.
fn name_problems(mut names: Vec<String>, main: Option<&BTreeSet<String>>) -> Vec<String> {
    let is_new = |name: &str| main.is_some_and(|main| !main.contains(name));
    // Main's files first, so that the new file of a clash is the one to rename.
    names.sort_by_key(|name| (is_new(name), name.clone()));
    let mut taken = BTreeSet::new();
    let mut problems = Vec::new();
    for name in &names {
        let Some(number) = parse(name) else {
            problems.push(format!(
                "docs/adr/{name}: name it ADR-NNNN-title.md, in lower case with hyphens after \
                 the number"
            ));
            continue;
        };
        if !taken.insert(number) {
            problems.push(format!(
                "docs/adr/{name}: the number is taken; {}",
                origin::RULE
            ));
        }
    }
    problems
}

/// The number of a well-formed ADR file name, `ADR-NNNN-title.md`.
fn parse(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("ADR-")?.strip_suffix(".md")?;
    let (number, title) = rest.split_once('-')?;
    let padded = number.len() == 4 || (number.len() > 4 && !number.starts_with('0'));
    let digits = padded && number.bytes().all(|b| b.is_ascii_digit());
    let kebab = !title.is_empty()
        && title
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'));
    (digits && kebab).then(|| number.parse().ok()).flatten()
}

#[cfg(test)]
mod tests;
