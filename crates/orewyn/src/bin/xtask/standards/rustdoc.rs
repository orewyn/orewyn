//! The rustdoc of the SDK follows the rules of ASD-STE100, Simplified Technical
//! English, that a script can check
//! ([coding standards](../../../../../../docs/design/coding-standards.md#rustdoc-of-the-sdk)).
//!
//! The dictionary of the standard, the active voice and the present tense are
//! for the reviewer. The rules are those of the pages of orewyn/docs, so that
//! a plugin author reads one language everywhere.

use super::sources::Source;

/// What a plugin author reads: the SDK, its macros and what the SDK re-exports.
const PUBLIC: [&str; 5] = [
    "crates/orewyn-sdk/src/",
    "crates/orewyn-macros/src/",
    "crates/orewyn-nbt/src/file",
    "crates/orewyn-shared/src/",
    "crates/orewyn/src/tools/harness/",
];
const WORDS: usize = 25;
const SENTENCES: usize = 6;
const FILLER: [&str; 22] = [
    "simply",
    "just",
    "easily",
    "obviously",
    "basically",
    "actually",
    "really",
    "very",
    "quite",
    "of course",
    "in order to",
    "note that",
    "please",
    "keep in mind",
    "it is worth",
    "feel free",
    "utilise",
    "utilize",
    "leverage",
    "seamless",
    "powerful",
    "robust",
];
const NOT_IS: [&str; 7] = [
    "it's", "that's", "there's", "what's", "let's", "here's", "i'm",
];

/// Reports each sentence of the rustdoc that breaks a rule.
pub(super) fn check(sources: &[Source], problems: &mut Vec<String>) {
    for source in sources
        .iter()
        .filter(|s| PUBLIC.iter().any(|p| s.path.starts_with(p)))
        .filter(|s| s.is_hand_written() && !s.is_test())
    {
        for (line, paragraph) in paragraphs(&source.text) {
            let wrong = wrong(&paragraph);
            problems.extend(wrong.map(|w| format!("{}:{line}: {w}", source.path)));
        }
    }
}

/// The paragraphs, list items and table rows of the doc comments, each with the
/// number of its first line. Code and headings are left out.
fn paragraphs(text: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let (mut open, mut code) = (false, false);
    for (index, line) in text.lines().enumerate() {
        let line = line.trim_start();
        let doc = line
            .strip_prefix("///")
            .or_else(|| line.strip_prefix("//!"));
        let Some(doc) = doc.map(str::trim) else {
            (open, code) = (false, false);
            continue;
        };
        if doc.starts_with("```") {
            code = !code;
            open = false;
            continue;
        }
        if code || doc.is_empty() || doc.starts_with('#') {
            open = false;
            continue;
        }
        let row = doc.starts_with('|');
        match out.last_mut().filter(|_| open && !row && !is_item(doc)) {
            Some((_, paragraph)) => {
                paragraph.push(' ');
                paragraph.push_str(doc);
            }
            None => out.push((index + 1, doc.to_owned())),
        }
        open = !row;
    }
    out
}

/// Whether the line starts an item of a list.
fn is_item(line: &str) -> bool {
    let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
    line.starts_with("- ")
        || line.starts_with("* ")
        || digits.len() < line.len() && digits.starts_with(". ")
}

/// What is wrong with one paragraph.
fn wrong(paragraph: &str) -> impl Iterator<Item = String> {
    let text = plain(paragraph);
    let mut out = Vec::new();
    if !text.starts_with('|') {
        let sentences = sentences(&text);
        for sentence in &sentences {
            let words = words(sentence).count();
            if words > WORDS {
                let start: String = sentence.chars().take(50).collect();
                out.push(format!(
                    "{words} words in a sentence, at most {WORDS}: \"{start}\""
                ));
            }
        }
        if sentences.len() > SENTENCES {
            out.push(format!(
                "{} sentences in a paragraph, at most {SENTENCES}",
                sentences.len()
            ));
        }
    }
    let lower = text.to_lowercase();
    let padded = format!(" {} ", words(&lower).collect::<Vec<_>>().join(" "));
    let has = |phrase: &&&str| padded.contains(&format!(" {phrase} "));
    out.extend(
        FILLER
            .iter()
            .find(has)
            .map(|f| format!("\"{f}\" is filler")),
    );
    out.extend(
        ["should", "may"]
            .iter()
            .find(has)
            .map(|w| format!("\"{w}\" is vague: use \"must\" or \"can\"")),
    );
    let short = words(&lower).find(|w| {
        NOT_IS.contains(w)
            || ["n't", "'re", "'ll", "'ve"]
                .iter()
                .any(|end| w.ends_with(end))
    });
    out.extend(short.map(|w| format!("write \"{w}\" in full")));
    if text.contains(';') {
        out.push("a semicolon: write two sentences".to_owned());
    }
    if text.contains(['\u{2014}', '\u{2013}']) {
        out.push("a dash: write two sentences or use a comma".to_owned());
    }
    out.into_iter()
}

/// The text without what is no prose: a piece of code is one word, and a link is its text.
fn plain(paragraph: &str) -> String {
    let mut out = String::new();
    for (index, part) in paragraph.split('`').enumerate() {
        out.push_str(if index % 2 == 0 { part } else { "Code" });
    }
    while let Some((before, rest)) = out.split_once("](") {
        let after = rest.split_once(')').map_or("", |(_, after)| after);
        out = format!("{before}{after}");
    }
    out.replace(['[', ']'], "")
}

/// Splits after a full stop, a question mark or an exclamation mark that a space follows.
fn sentences(text: &str) -> Vec<&str> {
    text.split_inclusive(". ")
        .flat_map(|s| s.split_inclusive("? "))
        .flat_map(|s| s.split_inclusive("! "))
        .filter(|s| words(s).next().is_some())
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{paragraphs, wrong};

    fn problems(text: &str) -> Vec<String> {
        paragraphs(text)
            .iter()
            .flat_map(|(_, p)| wrong(p))
            .collect()
    }

    #[test]
    fn plain_text_passes() {
        let text = "/// Sets the [time](https://a.b/c;d) of `a; b`. The host applies it after the call.\n\
                    ///\n/// ```\n/// let a = 1; // it's just code\n/// ```\n// This may stay; it's no rustdoc.\n";
        assert!(problems(text).is_empty(), "{:?}", problems(text));
    }

    #[test]
    fn each_rule_finds_its_text() {
        for (text, part) in [
            ("/// One; two.", "semicolon"),
            ("/// It doesn't stop.", "doesn't"),
            ("/// It's gone.", "it's"),
            ("/// A plugin may\n/// call it.", "\"may\""),
            ("/// Do this in order to win.", "filler"),
            ("/// One \u{2014} two.", "dash"),
            ("| a | b; c |", ""),
            ("/// | a | b; c |", "semicolon"),
        ] {
            let found = problems(text);
            assert_eq!(
                found.len(),
                usize::from(!part.is_empty()),
                "{text}: {found:?}"
            );
            assert!(found.iter().all(|p| p.contains(part)), "{found:?}");
        }
    }

    #[test]
    fn sentences_and_paragraphs_have_a_limit() {
        let long = format!("/// {}\n/// {}.", "word ".repeat(20), "word ".repeat(6));
        assert!(problems(&long)[0].starts_with("26 words"));
        assert_eq!(problems(&format!("/// {}", "One. ".repeat(7))).len(), 1);
        assert!(problems(&"/// - One. Two. Three. Four.\n".repeat(3)).is_empty());
    }
}
