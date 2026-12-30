//! Matches what a sender typed against the syntaxes of a command.

use std::collections::BTreeMap;

use super::fits::{block_end, fits, spans, vector, why};
use super::{ArgKind, CommandSpec, Part, Syntax, words};

/// A line that matched: which syntax and the text of each argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// The index of the syntax in the spec.
    pub syntax: usize,
    /// The text of each argument by name. A position is its three words.
    pub args: BTreeMap<String, String>,
}

impl Invocation {
    /// The text of an argument, empty when the syntax has none of this name.
    #[must_use]
    pub fn arg(&self, name: &str) -> &str {
        self.args.get(name).map_or("", String::as_str)
    }
}

/// No syntax fits the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// The byte of the arguments at which the best syntax stopped.
    pub at: usize,
    /// What vanilla says of the word there, for a number or a time.
    pub why: Option<String>,
}

/// How many words fitted, and what is wrong with the next one.
type Stop = (usize, Option<String>);

/// Matches one syntax against the start of a line; returns the arguments and the bytes used.
pub(super) fn prefix(syntax: &Syntax, line: &str) -> Option<(BTreeMap<String, String>, usize)> {
    let (args, count) = start(syntax, line).ok()?;
    let used = words(line).get(count).map_or(line.len(), |(at, _)| *at);
    Some((args, used))
}

/// Whether the whole line is the start of a syntax, its first `parts` parts.
pub(super) fn typed(syntax: &[Part], parts: usize, line: &str) -> bool {
    let head = syntax.get(..parts).unwrap_or_default();
    one(&head.to_vec(), line).is_ok()
}

/// Matches one syntax; on failure, how many words fitted.
fn one(syntax: &Syntax, line: &str) -> Result<BTreeMap<String, String>, Stop> {
    let (args, count) = start(syntax, line)?;
    if count < words(line).len() {
        return Err((count, None));
    }
    Ok(args)
}

/// The arguments at the start of a line and the words that they took.
fn start(syntax: &Syntax, line: &str) -> Result<(BTreeMap<String, String>, usize), Stop> {
    let words = words(line);
    let mut args = BTreeMap::new();
    let mut at = 0;
    for part in syntax {
        match part {
            Part::Literal(l) => {
                if words.get(at).is_none_or(|(_, w)| w != l) {
                    return Err((at, None));
                }
                at += 1;
            }
            Part::Arg { name, kind, .. } if spans(kind, words.get(at)) => {
                let start = words.get(at).ok_or((at, None))?.0;
                let rest = line.get(start..).unwrap_or_default();
                let value = rest.get(..block_end(rest)).unwrap_or(rest).trim_end();
                if !fits(kind, value) {
                    return Err((at, None));
                }
                args.insert(name.clone(), value.to_owned());
                let end = start + value.len();
                at += words.iter().skip(at).take_while(|(w, _)| *w < end).count();
            }
            Part::Arg { name, kind, .. } => {
                let (value, take) = counted(kind, line, &words, at)?;
                args.insert(name.clone(), value);
                at += take;
            }
        }
    }
    Ok((args, at))
}

/// The text of an argument that takes a set number of words from `at`, or all that
/// are left, and that number.
fn counted(
    kind: &ArgKind,
    line: &str,
    words: &[(usize, &str)],
    at: usize,
) -> Result<(String, usize), Stop> {
    let take = match kind {
        ArgKind::Position | ArgKind::BlockPos => 3,
        ArgKind::Rotation | ArgKind::Vec2 | ArgKind::ColumnPos => 2,
        k if k.greedy() => words.len().saturating_sub(at).max(1),
        _ => 1,
    };
    let found = words.get(at..at + take).ok_or((at, None))?;
    let bad = match kind {
        ArgKind::Position | ArgKind::BlockPos => vector(kind, found),
        _ => found.iter().position(|(_, w)| !fits(kind, w)),
    };
    if let Some(bad) = bad {
        let why = found.get(bad).and_then(|(_, w)| why(kind, w));
        return Err((at + bad, why));
    }
    let value = match (kind, found.first()) {
        // The text keeps its spaces.
        (k, Some((start, _))) if k.greedy() => line.get(*start..).unwrap_or_default().to_owned(),
        _ => found.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(" "),
    };
    Ok((value, take))
}

/// Finds the first syntax that fits the arguments, the line after the name.
///
/// # Errors
///
/// Where the syntax that got furthest stopped.
pub fn matches(spec: &CommandSpec, line: &str) -> Result<Invocation, Mismatch> {
    let mut furthest = (0, None);
    for (syntax, parts) in spec.syntaxes.iter().enumerate() {
        match one(parts, line) {
            Ok(args) => return Ok(Invocation { syntax, args }),
            Err(stop) => furthest = furthest.max(stop),
        }
    }
    let (count, why) = furthest;
    let at = words(line).get(count).map_or(line.len(), |(at, _)| *at);
    Err(Mismatch { at, why })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::command::parse_syntax;

    fn spec(syntaxes: &[&str]) -> CommandSpec {
        CommandSpec {
            name: "c".into(),
            aliases: Vec::new(),
            level: 0,
            description: String::new(),
            syntaxes: syntaxes
                .iter()
                .filter_map(|s| parse_syntax(s).ok())
                .collect(),
        }
    }

    #[test]
    fn a_block_argument_keeps_the_spaces_inside_its_brackets_and_quotes() {
        let s = spec(&["<block:block> <mode:keep|strict>"]);
        for block in [
            "chest{CustomName:\"My  chest\"}",
            "sign{a:['b }', \"c\\\" ]\"], d: 1}",
            "stone[facing=east, half=top]",
        ] {
            let got = matches(&s, &format!("{block} keep"));
            assert_eq!(got.map(|m| m.arg("block").to_owned()).as_deref(), Ok(block));
        }
        assert!(matches(&s, "chest{unclosed: 1 keep").is_err());
    }

    #[test]
    fn the_first_syntax_that_fits_gives_the_arguments() {
        let s = spec(&["<target:player>", "<from:players> <to:position>"]);
        let m = matches(&s, "@a ~ 64 ~-2.5").map(|m| (m.syntax, m.arg("to").to_owned()));
        assert_eq!(m, Ok((1, "~ 64 ~-2.5".to_owned())));
        // Which selectors an argument takes is said when the command runs.
        assert_eq!(matches(&s, "@a").map(|m| m.syntax), Ok(0));
        assert!(matches(&s, "@q").is_err());
    }

    #[test]
    fn text_takes_the_rest_and_a_mismatch_says_where() {
        let s = spec(&["<who:word> <what:text>"]);
        let what = matches(&s, "bob  hi   there").map(|m| m.arg("what").to_owned());
        assert_eq!(what, Ok("hi   there".to_owned()));
        assert_eq!(
            matches(&spec(&["set <n:int(0..5)>"]), "set 9").err(),
            Some(Mismatch {
                at: 4,
                why: Some("Integer must not be more than 5, found 9".into())
            })
        );
    }

    #[test]
    fn words_and_choices_with_capitals_match_as_written() {
        let s = spec(&["friendlyFire <value:never|hideForOwnTeam>"]);
        let value = matches(&s, "friendlyFire hideForOwnTeam").map(|m| m.arg("value").to_owned());
        assert_eq!(value, Ok("hideForOwnTeam".to_owned()));
        assert!(matches(&s, "friendlyfire never").is_err());
        assert!(matches(&s, "friendlyFire hideforownteam").is_err());
    }

    #[test]
    fn a_syntax_that_is_wrong_is_refused() {
        for bad in [
            "<a>",
            "<a:thing>",
            "<A:word>",
            "<a:text> b",
            "<a:int(2..1)>",
        ] {
            assert!(parse_syntax(bad).is_err(), "{bad}");
        }
    }
}
