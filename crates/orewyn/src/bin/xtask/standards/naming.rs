//! A product name is capitalised in prose: Orewyn
//! ([ADR-2676](../../../docs/adr/ADR-2676-product-names-are-capitalised.md)).

use std::fs;
use std::path::Path;

use anyhow::Result;

use super::sources;

/// This check, which has to spell what is refused.
const EXEMPT: &str = "crates/orewyn/src/bin/xtask/standards/naming.rs";

/// The names that Markdown prose capitalises.
const NAMES: [&str; 6] = ["orewyn", "fallow", "cooper", "lintel", "reeve", "mortise"];

/// Reports each tracked file or path that holds the old name, and each line of
/// Markdown prose that writes a product name in lower case. Accepted ADRs never
/// change, so their prose is not checked.
pub fn check(root: &Path, problems: &mut Vec<String>) -> Result<()> {
    for path in sources::tracked(root)?.split('\0') {
        if path.is_empty() || path == EXEMPT {
            continue;
        }
        if holds_old_name(path) {
            problems.push(format!("{path}: the path holds the old name"));
        }
        // Binary files and links to folders are not text.
        let Ok(text) = fs::read_to_string(root.join(path)) else {
            continue;
        };
        for (at, _) in text.lines().enumerate().filter(|(_, l)| holds_old_name(l)) {
            problems.push(format!("{path}:{}: holds the old name", at + 1));
        }
        let markdown = Path::new(path)
            .extension()
            .is_some_and(|e| e == "md" || e == "mdx");
        if markdown && !path.starts_with("docs/adr/") {
            for (number, name) in lower_case_names(&text) {
                problems.push(format!("{path}:{number}: capitalise \"{name}\" in prose"));
            }
        }
    }
    Ok(())
}

fn holds_old_name(line: &str) -> bool {
    line.to_ascii_lowercase().contains("loam")
}

/// The line number and name of each lower-case product name outside code fences.
fn lower_case_names(text: &str) -> Vec<(usize, &'static str)> {
    let mut fence: Option<String> = None;
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let start = line.trim_start();
        if let Some(open) = &fence {
            if start.starts_with(open.as_str()) {
                fence = None;
            }
        } else if start.starts_with("```") || start.starts_with("~~~") {
            let mark = start.chars().take_while(|c| start.starts_with(*c));
            fence = Some(mark.collect());
        } else if !(start.starts_with('[') && start.contains("]: ")) {
            let prose = prose(line);
            let names = NAMES.into_iter().filter(|name| stands_alone(&prose, name));
            found.extend(names.map(|name| (at + 1, name)));
        }
    }
    found
}

/// `line` without code spans, link targets, URLs and HTML tags.
fn prose(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let skipped = skipped(rest);
        if skipped == 0 {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        } else {
            out.push(' ');
            rest = &rest[skipped..];
        }
    }
    out
}

/// The bytes at the start of `rest` that are not prose.
fn skipped(rest: &str) -> usize {
    let past = |from: usize, end: &str| rest[from..].find(end).map(|at| from + at + end.len());
    let ticks = rest.len() - rest.trim_start_matches('`').len();
    if ticks > 0 {
        return past(ticks, &rest[..ticks]).unwrap_or(ticks);
    }
    if rest.starts_with("](") {
        return past(2, ")").unwrap_or(0);
    }
    if rest.starts_with("https://") || rest.starts_with("http://") {
        return rest
            .find(|c: char| c.is_whitespace() || c == ')' || c == '>')
            .unwrap_or(rest.len());
    }
    let tag = rest
        .strip_prefix('<')
        .and_then(|r| r.chars().next())
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!');
    if tag { past(1, ">").unwrap_or(0) } else { 0 }
}

/// Whether `prose` writes `name` as a word of its own, not as part of an
/// identifier such as `orewyn-net`, `orewyn.toml` or `orewyn/orewyn`.
fn stands_alone(prose: &str, name: &str) -> bool {
    prose.match_indices(name).any(|(at, _)| {
        let before = prose[..at].chars().next_back();
        let mut after = prose[at + name.len()..].chars();
        let (next, then) = (after.next(), after.next());
        let joined_before =
            before.is_some_and(|c| c.is_alphanumeric() || "-_/\\.:@#=$".contains(c));
        let joined_after = next.is_some_and(|c| {
            c.is_alphanumeric()
                || "_/\\=([{".contains(c)
                || "-.:#@".contains(c)
                    && then.is_some_and(|t| t.is_alphanumeric() || t == ':' || t == '*')
        });
        !joined_before && !joined_after
    })
}

#[cfg(test)]
mod tests {
    use super::{holds_old_name, lower_case_names};

    #[test]
    fn accepts_capitals_code_links_and_identifiers() {
        for text in [
            "Orewyn is a platform.",
            "Run `orewyn upgrade` or ``a `orewyn` b``.",
            "```sh\norewyn upgrade\n```",
            "~~~~\n```\norewyn\n~~~~",
            "[Fallow](https://github.com/orewyn/fallow) and <https://orewyn.com>.",
            "See https://orewyn.com/a and [the guide](../orewyn.md).",
            "[cooper]: ../cooper.md",
            "<img alt=\"orewyn\" src=\"a.svg\">",
            "The orewyn-net crate, orewyn.toml, orewyn::kernel and orewyn/web.",
            "An issue such as fallow#299, or vanilla:orewyn.",
        ] {
            assert_eq!(lower_case_names(text), [], "{text}");
        }
    }

    #[test]
    fn refuses_lower_case_names_in_prose() {
        for text in [
            "orewyn is a platform.",
            "# Add it to orewyn",
            "It is orewyn's own: **orewyn**.",
            "[fallow](https://github.com/orewyn/fallow)",
            "Built on orewyn. Next, `code`.",
            "description: Use with an orewyn plugin.",
        ] {
            assert_eq!(lower_case_names(text).len(), 1, "{text}");
        }
        let fenced = "```\ncooper\n```\ncooper";
        assert_eq!(lower_case_names(fenced), [(4, "cooper")]);
    }

    #[test]
    fn finds_the_old_name() {
        assert!(holds_old_name("crates/Loam-net"));
        assert!(!holds_old_name("Orewyn"));
    }
}
