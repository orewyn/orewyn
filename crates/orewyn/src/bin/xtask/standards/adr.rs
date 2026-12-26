//! An ADR is `ADR-NNNN-title.md`, and no two share a number. A new one takes
//! the next free number. Each repository numbers its own.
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
    problems.extend(name_problems(names, main.as_ref().map(|(_, main)| main)));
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
                .find(|new| !main.contains(*new) && new.get(8..) == old.get(8..))?;
            Some((old.as_str(), new.as_str()))
        })
        .collect()
}

/// Whether `after` is `before` with only the number in the heading changed.
fn same_but_number(before: &str, after: &str, old: &str, new: &str) -> bool {
    match (old.get(..8), new.get(..8)) {
        (Some(old), Some(new)) => before.replacen(old, new, 1) == after,
        _ => false,
    }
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
    let mut next = names
        .iter()
        .filter_map(|name| parse(name))
        .max()
        .unwrap_or(0);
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
            next += 1;
            problems.push(format!(
                "docs/adr/{name}: the number is taken; {next:04} is free"
            ));
        }
    }
    problems
}

/// The number of a well-formed ADR file name, `ADR-NNNN-title.md`.
fn parse(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("ADR-")?.strip_suffix(".md")?;
    let (number, title) = rest.split_once('-')?;
    let digits = number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit());
    let kebab = !title.is_empty()
        && title
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'));
    (digits && kebab).then(|| number.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The problems of a branch that adds `new` to a main that has `main`.
    fn problems(main: &[&str], new: &[&str]) -> Vec<String> {
        let names = main.iter().chain(new).map(|n| (*n).to_owned()).collect();
        let main = main.iter().map(|n| (*n).to_owned()).collect();
        name_problems(names, Some(&main))
    }

    #[test]
    fn numbered_names_pass() {
        let new = ["ADR-0002-b-0.1.0.md"];
        assert_eq!(problems(&["ADR-0001-a.md"], &new), [""; 0]);
    }

    #[test]
    fn a_taken_number_is_told_a_free_one() {
        let found = problems(&["ADR-0002-z.md"], &["ADR-0002-a.md"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("docs/adr/ADR-0002-a.md"), "{found:?}");
        assert!(found[0].contains("0003 is free"), "{found:?}");
    }

    #[test]
    fn a_badly_named_file_is_a_problem() {
        let new = [
            "notes.md",
            "0001-a.md",
            "i0473-a.md",
            "ADR-12-short.md",
            "ADR-0003-Upper.md",
        ];
        assert_eq!(problems(&[], &new).len(), new.len());
    }

    #[test]
    fn only_a_clashing_number_is_renumbered() {
        let set = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        let main: BTreeSet<String> = set(&["ADR-0001-a.md", "ADR-0001-b.md", "ADR-0002-c.md"]);
        let names: Vec<String> = ["ADR-0001-a.md", "ADR-0003-b.md", "ADR-0004-c.md"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(renames(&main, &names), [("ADR-0001-b.md", "ADR-0003-b.md")]);
        let same = same_but_number(
            "# ADR-0001. B\n",
            "# ADR-0003. B\n",
            "ADR-0001-b.md",
            "ADR-0003-b.md",
        );
        assert!(same);
        let edited = same_but_number(
            "# ADR-0001. B\n",
            "# ADR-0003. Other\n",
            "ADR-0001-b.md",
            "ADR-0003-b.md",
        );
        assert!(!edited);
        let diff = "D\tdocs/adr/ADR-0001-b.md\nA\tdocs/adr/ADR-0003-b.md\n";
        assert!(frozen_problems(diff, &set(&["ADR-0001-b.md"])).is_empty());
    }

    #[test]
    fn a_changed_or_deleted_adr_is_refused() {
        let diff = "M\tdocs/adr/ADR-0001-a.md\nD\tdocs/adr/ADR-0002-b.md\n\
                    A\tdocs/adr/ADR-0003-c.md\nM\tdocs/adr/README.md\n";
        let found = frozen_problems(diff, &BTreeSet::new());
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("docs/adr/ADR-0001-a.md"), "{found:?}");
    }
}
