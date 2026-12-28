//! A new ADR takes the number of the issue that its pull request closes, or
//! else that of the pull request
//! ([ADR-2564](../../../../docs/adr/ADR-2564-an-adr-takes-the-number-of-its-issue.md)).
//!
//! Only the run of a pull request knows both, from the event that started it.

use std::env;
use std::fs;

use anyhow::{Context, Result};
use serde_json::Value;

/// What a new ADR is called, for the messages.
pub const RULE: &str = "take the number of the issue that the pull request closes, or else the \
                        number of the pull request (docs/adr/README.md)";

/// The last number that was counted up. Issues have passed it.
///
/// ponytail: a new record may still take a number up to here, because open pull
/// requests hold some. Set it to 0 once those are merged.
const LAST_COUNTED: u32 = 825;

/// Checks the ADRs that a pull request adds. Any other run passes.
pub fn check<'a>(new: impl Iterator<Item = &'a String>, problems: &mut Vec<String>) -> Result<()> {
    if env::var("GITHUB_EVENT_NAME").as_deref() != Ok("pull_request") {
        return Ok(());
    }
    let path = env::var("GITHUB_EVENT_PATH").context("the run has no event file")?;
    let event = fs::read_to_string(&path).with_context(|| format!("reading {path}"))?;
    let event = serde_json::from_str(&event).with_context(|| format!("parsing {path}"))?;
    let allowed = numbers(&event).context("the event names no pull request")?;
    problems.extend(new.filter_map(|name| problem(name, &allowed)));
    Ok(())
}

/// The number of the pull request, then those of the issues that it closes.
fn numbers(event: &Value) -> Option<Vec<u32>> {
    let request = event.get("pull_request")?;
    let own = u32::try_from(request.get("number")?.as_u64()?).ok()?;
    let body = request
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default();
    Some([vec![own], closed(body)].concat())
}

/// The issues of this repository that GitHub closes for `body`: a keyword
/// followed by `#n`.
fn closed(body: &str) -> Vec<u32> {
    let words: Vec<&str> = body.split_whitespace().collect();
    words
        .windows(2)
        .filter_map(|pair| match pair {
            [keyword, issue] if closes(keyword) => issue
                .strip_prefix('#')?
                .trim_end_matches(|c: char| !c.is_ascii_digit())
                .parse()
                .ok(),
            _ => None,
        })
        .collect()
}

fn closes(word: &str) -> bool {
    let word = word
        .trim_matches(|c: char| !c.is_ascii_alphabetic())
        .to_ascii_lowercase();
    matches!(
        word.as_str(),
        "close"
            | "closes"
            | "closed"
            | "fix"
            | "fixes"
            | "fixed"
            | "resolve"
            | "resolves"
            | "resolved"
    )
}

/// What is wrong with the number of the new ADR `name`. A name without a
/// number is the problem of another check.
fn problem(name: &str, allowed: &[u32]) -> Option<String> {
    let number = super::parse(name)?;
    if number <= LAST_COUNTED || allowed.contains(&number) {
        return None;
    }
    let allowed: Vec<String> = allowed.iter().map(|n| format!("{n:04}")).collect();
    Some(format!("docs/adr/{name}: {RULE}: {}", allowed.join(" or ")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_pull_request_offers_its_own_number_and_those_of_its_issues() {
        let body = "Text #7.\n\nCloses #2564, fixes: #12.\nSee closes orewyn/docs#3";
        let event = json!({"pull_request": {"number": 2570, "body": body}});
        assert_eq!(numbers(&event), Some(vec![2570, 2564, 12]));
        let bare = json!({"pull_request": {"number": 2570, "body": null}});
        assert_eq!(numbers(&bare), Some(vec![2570]));
        assert_eq!(numbers(&json!({})), None);
    }

    #[test]
    fn only_the_offered_and_the_counted_numbers_pass() {
        let allowed = [2570, 2564];
        for name in ["ADR-2564-a.md", "ADR-2570-b.md", "ADR-0825-c.md"] {
            assert_eq!(problem(name, &allowed), None);
        }
        let found = problem("ADR-0826-d.md", &allowed).unwrap();
        assert!(found.contains("2570 or 2564"), "{found}");
    }
}
