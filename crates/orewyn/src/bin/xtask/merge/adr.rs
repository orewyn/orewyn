//! Two pull requests can each take the same free ADR number and pass alone,
//! so the merge compares the added ADRs with main as it is now, and with the
//! commit that it made
//! ([ADR-0619](../../../docs/adr/ADR-0619-a-record-with-a-clashing-number-is-renumbered.md)).

use anyhow::{Result, ensure};

use super::gh;

/// The paths that pull request `number` adds, or renames a file to.
pub(super) fn added(number: u64) -> Result<String> {
    let files = format!("repos/{{owner}}/{{repo}}/pulls/{number}/files?per_page=100");
    gh(&[
        &files,
        "--paginate",
        "--jq",
        r#".[] | select(.status == "added" or .status == "renamed") | .filename"#,
    ])
}

/// Fails when a path in `added` is an ADR whose number another file has at
/// the commit or branch `at`.
pub(super) fn free_numbers(added: &str, at: &str) -> Result<()> {
    let folder = format!("repos/{{owner}}/{{repo}}/contents/docs/adr?ref={at}");
    let main = or_no_files(gh(&[&folder, "--jq", ".[].path"]))?;
    let taken = clashes(added, &main);
    ensure!(
        taken.is_empty(),
        "main already has an ADR with the number of {}: take the next free one",
        taken.join(", ")
    );
    Ok(())
}

/// A main without `docs/adr/` has no ADRs: GitHub answers 404 for the folder,
/// as on the first pull request of a new repository.
fn or_no_files(listing: Result<String>) -> Result<String> {
    match listing {
        Err(e) if e.to_string().contains("(HTTP 404)") => Ok(String::new()),
        other => other,
    }
}

/// The paths in `added` that share an ADR number with another file of `main`.
fn clashes<'a>(added: &'a str, main: &str) -> Vec<&'a str> {
    added
        .lines()
        .filter(|path| {
            number(path).is_some_and(|n| {
                main.lines()
                    .any(|other| other != *path && number(other) == Some(n))
            })
        })
        .collect()
}

/// The number of `docs/adr/ADR-NNNN-title.md`.
fn number(path: &str) -> Option<&str> {
    path.strip_prefix("docs/adr/ADR-")?
        .split_once('-')
        .map(|(n, _)| n)
}

#[cfg(test)]
mod tests {
    use anyhow::anyhow;

    use super::*;

    #[test]
    fn a_main_without_an_adr_folder_has_no_adrs() {
        let missing = Err(anyhow!("gh api failed: gh: Not Found (HTTP 404)"));
        assert_eq!(or_no_files(missing).unwrap(), "");
        let refused = Err(anyhow!("gh api failed: gh: Bad credentials (HTTP 401)"));
        assert!(or_no_files(refused).is_err());
    }

    #[test]
    fn a_number_that_main_uses_clashes() {
        let main = "docs/adr/ADR-0284-a.md\ndocs/adr/ADR-0285-b.md";
        assert_eq!(
            clashes("docs/adr/ADR-0284-c.md\nsrc/x.rs", main),
            ["docs/adr/ADR-0284-c.md"]
        );
        assert!(clashes("docs/adr/ADR-0286-c.md", main).is_empty());
    }

    #[test]
    fn the_later_of_two_merges_sees_both_records() {
        let merged = "docs/adr/ADR-0286-a.md\ndocs/adr/ADR-0286-b.md";
        let own = "docs/adr/ADR-0286-b.md";
        assert_eq!(clashes(own, merged), [own]);
        assert!(clashes(own, own).is_empty());
    }
}
