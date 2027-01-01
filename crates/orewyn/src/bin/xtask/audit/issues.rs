//! `cargo xtask audit-issues`: every issue that the vanilla audit names is still open.
//!
//! It asks GitHub, so it is not part of `cargo xtask check`: an issue that closes in another
//! repository never turns a pull request or main red. A scheduled workflow runs it
//! ([ADR-3621](../../../../../../docs/adr/ADR-3621-a-scheduled-check-asks-for-the-issues-of-the-audit.md)).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, ensure};

use super::{State, TABLES, rows};
use crate::merge::gh;
use crate::workspace_root;

/// The repositories whose issues a row names.
const REPOSITORIES: [&str; 2] = ["orewyn", "fallow"];

/// How many issues GitHub gives on one page.
const PAGE: usize = 100;

/// An issue, as its repository and its number.
type Issue = (String, u32);

/// The issues that `text` names as `<repository>#<number>`, `orewyn/` in front or not.
fn named(text: &str) -> impl Iterator<Item = Issue> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
        .filter_map(|word| word.split_once('#'))
        .filter(|(repository, _)| REPOSITORIES.contains(repository))
        .filter_map(|(repository, number)| Some((repository.to_owned(), number.parse().ok()?)))
}

/// Each issue that a row names, with the entries of the first row that names it.
fn of_the_audit() -> Result<BTreeMap<Issue, String>> {
    let root = workspace_root();
    let mut issues = BTreeMap::new();
    for table in TABLES {
        for row in rows(table.text, &root)? {
            let state = match row.state {
                State::Open(repository, number) => Some((repository.to_owned(), number)),
                State::Done | State::Nobody => None,
            };
            for issue in state.into_iter().chain(named(&row.note)) {
                let place = format!("{}: {}", table.title, row.entries.join(" "));
                issues.entry(issue).or_insert(place);
            }
        }
    }
    Ok(issues)
}

/// The open issues of `repository`.
fn open(repository: &str) -> Result<BTreeSet<Issue>> {
    let mut open = BTreeSet::new();
    for page in 1_u32.. {
        let path =
            format!("repos/orewyn/{repository}/issues?state=open&per_page={PAGE}&page={page}");
        // A pull request is listed too, and is no issue.
        let filter = r#".[] | if .pull_request then "-" else .number end"#;
        let answer = gh(&["api", &path, "--jq", filter])?;
        let numbers = answer.lines().filter_map(|line| line.parse().ok());
        open.extend(numbers.map(|number| (repository.to_owned(), number)));
        if answer.lines().count() < PAGE {
            break;
        }
    }
    Ok(open)
}

/// One line for each issue of `named` that is not among the `open` ones.
fn closed(named: &BTreeMap<Issue, String>, open: &BTreeSet<Issue>) -> Vec<String> {
    named
        .iter()
        .filter(|(issue, _)| !open.contains(issue))
        .map(|((repository, number), place)| format!("{repository}#{number} in {place}"))
        .collect()
}

pub(crate) fn run() -> Result<()> {
    let named = of_the_audit()?;
    let mut still = BTreeSet::new();
    for repository in REPOSITORIES {
        still.extend(open(repository)?);
    }
    let closed = closed(&named, &still);
    ensure!(
        closed.is_empty(),
        "the vanilla audit names issues that are not open. Mark each row `done` with its evidence, \
         or name the open issue that has the rest:\n{}",
        closed.join("\n")
    );
    eprintln!("all {} issues of the vanilla audit are open", named.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::{closed, named, of_the_audit};

    #[test]
    fn a_note_names_issues_of_the_two_repositories() {
        let found: Vec<_> = named("fallow#4, orewyn/orewyn#5 (web#6, `a#b`)").collect();
        assert_eq!(found, [("fallow".to_owned(), 4), ("orewyn".to_owned(), 5)]);
    }

    #[test]
    fn an_issue_that_is_not_open_is_reported() {
        let named = BTreeMap::from([
            (("fallow".to_owned(), 1), "Items: a".to_owned()),
            (("orewyn".to_owned(), 1), "Items: b".to_owned()),
        ]);
        let open = BTreeSet::from([("orewyn".to_owned(), 1)]);
        assert_eq!(closed(&named, &open), ["fallow#1 in Items: a"]);
    }

    #[test]
    fn the_audit_names_issues() {
        assert!(!of_the_audit().unwrap().is_empty());
    }
}
