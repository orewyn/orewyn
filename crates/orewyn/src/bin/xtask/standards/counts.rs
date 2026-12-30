//! A rule that main broke in places when it came: a list keeps the count of each such file,
//! and the counts only go down. A file that no list names has none
//! ([ADR-3110](../../../../../../docs/adr/ADR-3110-a-list-of-fixed-waits-takes-what-main-has.md)).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::sources::Source;

/// How many places each file has or may have.
pub(super) type Counts = BTreeMap<String, usize>;

/// One such rule.
pub(super) struct Ratchet {
    /// The folder of the lists. Each file there is the part of one issue, so that two pull
    /// requests that shorten the lists never touch the same file.
    pub(super) old: &'static str,
    /// What is counted, in the plural.
    pub(super) what: &'static str,
    /// What to write instead.
    pub(super) instead: &'static str,
    /// The lines of a file that break the rule, from its path and its text.
    pub(super) find: fn(&str, &str) -> syn::Result<Vec<usize>>,
}

impl Ratchet {
    /// Reports each file with more or fewer places than its list says, and each list that
    /// grew since the branch left main.
    pub(super) fn check<'a>(
        &self,
        root: &Path,
        sources: impl Iterator<Item = &'a Source>,
        problems: &mut Vec<String>,
    ) -> Result<()> {
        let mut listed = Counts::new();
        for list in self.lists(root)? {
            let text = fs::read_to_string(root.join(self.old).join(&list))?;
            read(self.old, &list, &text, &mut listed, problems);
        }
        let mut found = BTreeMap::new();
        for Source { path, text } in sources {
            let lines = (self.find)(path, text).with_context(|| format!("parsing {path}"))?;
            if !lines.is_empty() {
                found.insert(path.clone(), lines);
            }
        }
        self.compare(&found, &listed, problems);
        if let Some((base, main)) = self.on_main(root)? {
            let main = self.with_code_of_main(root, &base, main, &listed)?;
            self.grown(&main, &listed, |path| root.join(path).exists(), problems);
        }
        Ok(())
    }

    /// The names of the lists, sorted. There is no folder once the last one is gone.
    fn lists(&self, root: &Path) -> Result<Vec<String>> {
        let folder = root.join(self.old);
        let mut names = Vec::new();
        if folder.exists() {
            for entry in fs::read_dir(folder)? {
                names.push(entry?.file_name().to_string_lossy().into_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    pub(super) fn compare(
        &self,
        found: &BTreeMap<String, Vec<usize>>,
        listed: &Counts,
        problems: &mut Vec<String>,
    ) {
        let (what, instead, old) = (self.what, self.instead, self.old);
        for (path, lines) in found {
            let allowed = listed.get(path).copied().unwrap_or(0);
            if lines.len() > allowed {
                let at: Vec<String> = lines.iter().map(ToString::to_string).collect();
                problems.push(format!(
                    "{path}: {} {what}, at the lines {}, and {allowed} are allowed: {instead}",
                    lines.len(),
                    at.join(", ")
                ));
            }
        }
        for (path, count) in listed {
            let left = found.get(path).map_or(0, Vec::len);
            if left < *count {
                problems.push(format!(
                    "{path}: {left} {what} are left and its list in {old}/ says {count}: lower \
                     it, or remove the line at 0"
                ));
            }
        }
    }

    /// `main`, with the count that the code of main has for each file that is listed with more
    /// than main lists. Pull requests that merge at the same time can leave main with more
    /// than its lists say, and the pull request that lists those adds none.
    pub(super) fn with_code_of_main(
        &self,
        root: &Path,
        base: &str,
        mut main: Counts,
        listed: &Counts,
    ) -> Result<Counts> {
        for (path, count) in listed {
            let before = main.get(path).copied().unwrap_or(0);
            if *count <= before {
                continue;
            }
            let Some(text) = super::git_text(root, &["show", &format!("{base}:{path}")])? else {
                continue;
            };
            let there = (self.find)(path, &text)
                .with_context(|| format!("parsing {path} of main"))?
                .len();
            if there > before {
                main.insert(path.clone(), there);
            }
        }
        Ok(main)
    }

    /// The commit where the branch left `origin/main` and its lists, or `None` when main has
    /// none to compare with.
    fn on_main(&self, root: &Path) -> Result<Option<(String, Counts)>> {
        let Some(base) = super::git_text(root, &["merge-base", "origin/main", "HEAD"])? else {
            return Ok(None);
        };
        let base = base.trim();
        let folder = format!("{}/", self.old);
        let names = super::git_text(root, &["ls-tree", "--name-only", base, &folder])?;
        let mut counts = Counts::new();
        for path in names.unwrap_or_default().lines() {
            let text = super::git_text(root, &["show", &format!("{base}:{path}")])?;
            // What is wrong with a list of main is a problem of main.
            read(
                self.old,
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
    pub(super) fn grown(
        &self,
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
                    "{path}: the list of old {} only gets shorter, and it has {count} where \
                     main has {}",
                    self.what,
                    before.unwrap_or(0)
                ));
            }
        }
    }
}

/// Adds the lines `<path> <count>` of one list to `counts`.
pub(super) fn read(
    old: &str,
    list: &str,
    text: &str,
    counts: &mut Counts,
    problems: &mut Vec<String>,
) {
    for line in text.lines() {
        let entry = line.split_once(' ');
        let entry = entry.and_then(|(path, n)| Some((path, n.parse().ok().filter(|&n| n > 0)?)));
        let Some((path, count)) = entry else {
            problems.push(format!("{old}/{list}: `{line}` is not `<path> <count>`"));
            continue;
        };
        if counts.insert(path.to_owned(), count).is_some() {
            problems.push(format!("{old}/{list}: {path} is listed twice"));
        }
    }
}
