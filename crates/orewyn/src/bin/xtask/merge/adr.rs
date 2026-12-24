//! Two pull requests for one issue can each add its ADR number and pass alone,
//! so the merge compares the added ADRs with main as it is now.

use anyhow::{Result, ensure};

use super::gh;

/// Fails when pull request `number` adds an ADR whose number main has taken.
pub(super) fn free_numbers(number: u64) -> Result<()> {
    let files = format!("repos/{{owner}}/{{repo}}/pulls/{number}/files?per_page=100");
    let added = gh(&[
        &files,
        "--paginate",
        "--jq",
        r#".[] | select(.status == "added") | .filename"#,
    ])?;
    let main = or_no_files(gh(&[
        "repos/{owner}/{repo}/contents/docs/adr?ref=main",
        "--jq",
        ".[].path",
    ]))?;
    let taken = clashes(&added, &main);
    ensure!(
        taken.is_empty(),
        "main already has an ADR with the number of {}: name it after its issue, iNNNN-title.md, or iNNNN.2-title.md for a second one",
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

/// The number of `docs/adr/NNNN-title.md`.
fn number(path: &str) -> Option<&str> {
    path.strip_prefix("docs/adr/")?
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
        let main = "docs/adr/0284-a.md\ndocs/adr/0285-b.md";
        assert_eq!(
            clashes("docs/adr/0284-c.md\nsrc/x.rs", main),
            ["docs/adr/0284-c.md"]
        );
        assert!(clashes("docs/adr/0286-c.md", main).is_empty());
    }
}
