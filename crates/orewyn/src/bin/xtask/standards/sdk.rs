//! The public API of the SDK follows its conventions
//! ([coding standards](../../../../../../docs/design/coding-standards.md#api-of-the-sdk)).
//!
//! An item that broke a rule before the rule existed is in
//! `crates/orewyn-sdk/conventions.toml`, with the issue that corrects it. The
//! list can only get shorter: an item that no longer breaks its rule must go.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use super::sources::Source;

mod reexports;
mod rules;
mod words;

const SRC: &str = "crates/orewyn-sdk/src/";
const PENDING: &str = "crates/orewyn-sdk/conventions.toml";
/// What the macros expand to and what tests hold. No plugin code names it.
const NOT_API: [&str; 4] = ["rt/", "rt.rs", "export", "world.rs"];

/// An item, such as `Ctx::block`, and the rule that it breaks.
type Breach = (String, String);

#[derive(Deserialize)]
struct Pending {
    pending: Vec<Group>,
}

/// Items that one issue corrects.
#[derive(Deserialize)]
struct Group {
    rule: String,
    issue: u32,
    items: Vec<String>,
}

pub(super) fn check(root: &Path, sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let mut found = BTreeSet::new();
    let mut api = Vec::new();
    for source in sources.iter().filter(|s| !s.is_test()) {
        let Some(name) = source.path.strip_prefix(SRC) else {
            continue;
        };
        if !NOT_API.iter().any(|p| name.starts_with(p)) {
            let breaches = rules::breaches(&source.text);
            found.extend(breaches.with_context(|| format!("parsing {}", source.path))?);
            api.push(source);
        }
    }
    reexports::check(&api, sources, &mut found, problems)?;
    let text =
        fs::read_to_string(root.join(PENDING)).with_context(|| format!("reading {PENDING}"))?;
    let pending: Pending = toml::from_str(&text).with_context(|| format!("parsing {PENDING}"))?;
    compare(&found, &pending, problems);
    Ok(())
}

/// Reports what the list does not hold, and what it holds without need.
fn compare(found: &BTreeSet<Breach>, pending: &Pending, problems: &mut Vec<String>) {
    let mut listed = BTreeSet::new();
    for group in &pending.pending {
        for item in &group.items {
            let breach = (item.clone(), group.rule.clone());
            if !found.contains(&breach) {
                problems.push(format!(
                    "{PENDING}: `{item}` no longer breaks the rule \"{}\" (#{}): remove it",
                    group.rule, group.issue
                ));
            }
            listed.insert(breach);
        }
    }
    problems.extend(found.difference(&listed).map(|(item, rule)| {
        format!(
            "orewyn-sdk: `{item}` breaks the rule \"{rule}\": {} (docs/design/coding-standards.md)",
            rules::advice(rule)
        )
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_can_only_get_shorter() {
        let breach = |item: &str| (item.to_owned(), "verb".to_owned());
        let found = BTreeSet::from([breach("Ctx::old"), breach("Ctx::new")]);
        let text = "[[pending]]\nrule = \"verb\"\nissue = 1\nitems = [\"Ctx::old\", \"Ctx::gone\"]";
        let mut problems = Vec::new();
        compare(&found, &toml::from_str(text).unwrap(), &mut problems);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("`Ctx::gone` no longer breaks"));
        assert!(problems[1].contains("`Ctx::new` breaks the rule"));
    }
}
