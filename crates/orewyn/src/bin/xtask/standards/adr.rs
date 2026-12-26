//! A new ADR is named after its issue: `iNNNN-title.md`, then
//! `iNNNN.2-title.md` for a second one of that issue
//! ([ADR i0473](../../../docs/adr/i0473-adr-numbers-come-from-issues.md)).
//! Issue numbers are unique, so two pull requests cannot take the same one.
//! Older ADRs keep their `NNNN-title.md`; `.TEMPLATE.md` and `README.md` are
//! not ADRs.
//!
//! An ADR on main never changes ([the ADR rules](../../../docs/adr/README.md)):
//! once main has `README.md`, editing, renaming or deleting one is refused.
//!
//! "New" means a file that `docs/adr/` did not have where the branch left
//! `origin/main`.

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
        problems.extend(frozen_problems(&git(root, &diff)?.unwrap_or_default()));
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

/// The ADRs that `git diff --name-status` shows as changed or gone.
fn frozen_problems(diff: &str) -> Vec<String> {
    diff.lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(status, path)| {
            let name = path.strip_prefix("docs/adr/");
            *status != "A" && name.is_some_and(|name| parse(name).is_some())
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
    let mut taken: BTreeSet<&str> = BTreeSet::new();
    let mut problems = Vec::new();
    for name in &names {
        let Some((id, title)) = parse(name) else {
            problems.push(format!(
                "docs/adr/{name}: name it iNNNN-title.md after its issue, with at least four \
                 digits, in lower case with hyphens"
            ));
            continue;
        };
        let issue = id.starts_with('i');
        let fresh = taken.insert(id);
        if !issue && is_new(name) {
            problems.push(format!(
                "docs/adr/{name}: a new ADR takes the number of its issue: name it \
                 iNNNN-{title}.md (issue 473 gives i0473-{title}.md)"
            ));
        } else if !fresh {
            problems.push(if issue {
                let next = second_name(id, &names);
                format!("docs/adr/{name}: {id} is taken; name it {next}-{title}.md")
            } else {
                format!("docs/adr/{name}: {id} is taken; an ADR number is used once")
            });
        }
    }
    problems
}

/// The first free `iNNNN.K` for another ADR of the issue of `id`.
fn second_name(id: &str, names: &[String]) -> String {
    let issue = id.split_once('.').map_or(id, |(issue, _)| issue);
    let mut k = 2;
    while names
        .iter()
        .any(|name| parse(name).is_some_and(|(id, _)| id == format!("{issue}.{k}")))
    {
        k += 1;
    }
    format!("{issue}.{k}")
}

/// The number and the title of a well-formed ADR file name. The number is
/// `NNNN`, `iNNNN` or `iNNNN.K` with `K` from 2.
fn parse(name: &str) -> Option<(&str, &str)> {
    let (id, rest) = name.split_once('-')?;
    let title = rest.strip_suffix(".md")?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let number = match id.strip_prefix('i') {
        Some(issue) => {
            let (issue, k) = issue
                .split_once('.')
                .map_or((issue, None), |(i, k)| (i, Some(k)));
            let padded = issue.len() == 4 || (issue.len() > 4 && !issue.starts_with('0'));
            let suffix = k.is_none_or(|k| digits(k) && !k.starts_with('0') && k != "1");
            digits(issue) && padded && suffix
        }
        None => id.len() == 4 && digits(id),
    };
    let kebab = !title.is_empty()
        && title
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'));
    (number && kebab).then_some((id, title))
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
    fn old_names_and_issue_names_pass() {
        let new = ["i0473-c.md", "i0473.2-d.md", "i12000-e.md"];
        assert_eq!(problems(&["0001-a.md", "0002-b-0.1.0.md"], &new), [""; 0]);
    }

    #[test]
    fn a_new_old_style_number_is_told_the_issue_form() {
        for new in ["0712-b.md", "0001-b.md"] {
            let found = problems(&["0001-a.md"], &[new]);
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].contains("iNNNN-b.md"), "{found:?}");
        }
    }

    #[test]
    fn a_changed_or_deleted_adr_is_refused() {
        let diff = "M\tdocs/adr/0001-a.md\nD\tdocs/adr/i0473-b.md\nA\tdocs/adr/i0474-c.md\nM\tdocs/adr/README.md\n";
        let found = frozen_problems(diff);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("docs/adr/0001-a.md"), "{found:?}");
    }

    #[test]
    fn a_second_adr_of_an_issue_is_told_its_name() {
        let found = problems(&["i0473-z.md"], &["i0473-a.md"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("docs/adr/i0473-a.md"), "{found:?}");
        assert!(found[0].contains("i0473.2-a.md"), "{found:?}");
        let third = problems(&["i0473-a.md", "i0473.2-b.md"], &["i0473.2-c.md"]);
        assert!(third[0].contains("i0473.3-c.md"), "{third:?}");
    }

    #[test]
    fn a_badly_named_file_is_a_problem() {
        let new = [
            "notes.md",
            "12-short.md",
            "0003-Upper.md",
            "i473-unpadded.md",
            "i00473-padded.md",
            "i0473.1-first.md",
        ];
        assert_eq!(problems(&[], &new).len(), new.len());
    }

    #[test]
    fn without_a_main_only_form_and_clashes_count() {
        let names = ["0001-a.md", "0001-b.md", "0712-c.md"];
        let found = name_problems(names.map(str::to_owned).to_vec(), None);
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
