//! Matches what a sender typed against the syntaxes of a command.

use std::collections::BTreeMap;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mismatch {
    /// The byte of the arguments at which the best syntax stopped.
    pub at: usize,
}

fn coordinate(word: &str) -> bool {
    let rest = word.strip_prefix('~').unwrap_or(word);
    (word.starts_with('~') && rest.is_empty()) || rest.parse::<f64>().is_ok_and(f64::is_finite)
}

/// A coordinate of a block: a whole number, or `~` with any offset.
fn block_coordinate(word: &str) -> bool {
    if word.starts_with('~') {
        coordinate(word)
    } else {
        word.parse::<i32>().is_ok()
    }
}

fn selector(word: &str, many: bool) -> bool {
    match word.strip_prefix('@') {
        Some("s" | "p") => true,
        Some("a") => many,
        Some(_) => false,
        None => word.len() <= 16,
    }
}

/// Whether a word fits a one-word argument.
pub(super) fn fits(kind: &ArgKind, word: &str) -> bool {
    match kind {
        ArgKind::Word
        | ArgKind::Text
        | ArgKind::Block
        | ArgKind::BlockPredicate
        | ArgKind::Structure
        | ArgKind::Biome
        | ArgKind::Poi => true,
        ArgKind::BlockPos => block_coordinate(word),
        ArgKind::Int { min, max } => word.parse::<i32>().is_ok_and(|v| v >= *min && v <= *max),
        ArgKind::Bool => word == "true" || word == "false",
        ArgKind::Player => selector(word, false),
        ArgKind::Players => selector(word, true),
        ArgKind::Position => coordinate(word),
        ArgKind::Choice(c) => c.iter().any(|c| c == word),
    }
}

/// Where the block argument that starts `rest` ends: at the first space outside its
/// brackets and quotes. So `chest{CustomName:"My chest"}` is one argument.
fn block_end(rest: &str) -> usize {
    let (mut depth, mut quote, mut escaped) = (0usize, None, false);
    for (at, c) in rest.char_indices() {
        if let Some(open) = quote {
            if !escaped && c == open {
                quote = None;
            }
            escaped = !escaped && c == '\\';
            continue;
        }
        match c {
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            '"' | '\'' if depth > 0 => quote = Some(c),
            ' ' if depth == 0 => return at,
            _ => {}
        }
    }
    rest.len()
}

/// Matches one syntax; on failure, how many words fitted.
fn one(syntax: &Syntax, line: &str) -> Result<BTreeMap<String, String>, usize> {
    let words = words(line);
    let mut args = BTreeMap::new();
    let mut at = 0;
    for part in syntax {
        match part {
            Part::Literal(l) => {
                if words.get(at).is_none_or(|(_, w)| w != l) {
                    return Err(at);
                }
                at += 1;
            }
            Part::Arg {
                name,
                kind: ArgKind::Block | ArgKind::BlockPredicate,
            } => {
                let start = words.get(at).ok_or(at)?.0;
                let rest = line.get(start..).unwrap_or_default();
                let value = rest.get(..block_end(rest)).unwrap_or(rest).trim_end();
                args.insert(name.clone(), value.to_owned());
                let end = start + value.len();
                at += words.iter().skip(at).take_while(|(w, _)| *w < end).count();
            }
            Part::Arg { name, kind } => {
                let take = match kind {
                    ArgKind::Position | ArgKind::BlockPos => 3,
                    ArgKind::Text => words.len().saturating_sub(at).max(1),
                    _ => 1,
                };
                let found = words.get(at..at + take).ok_or(at)?;
                if let Some(bad) = found.iter().position(|(_, w)| !fits(kind, w)) {
                    return Err(at + bad);
                }
                let value = match (kind, found.first()) {
                    // The text keeps its spaces.
                    (ArgKind::Text, Some((start, _))) => {
                        line.get(*start..).unwrap_or_default().to_owned()
                    }
                    _ => found.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(" "),
                };
                args.insert(name.clone(), value);
                at += take;
            }
        }
    }
    if at < words.len() {
        return Err(at);
    }
    Ok(args)
}

/// Finds the first syntax that fits the arguments, the line after the name.
///
/// # Errors
///
/// Where the syntax that got furthest stopped.
pub fn matches(spec: &CommandSpec, line: &str) -> Result<Invocation, Mismatch> {
    let mut furthest = 0;
    for (syntax, parts) in spec.syntaxes.iter().enumerate() {
        match one(parts, line) {
            Ok(args) => return Ok(Invocation { syntax, args }),
            Err(words_ok) => furthest = furthest.max(words_ok),
        }
    }
    let at = words(line).get(furthest).map_or(line.len(), |(at, _)| *at);
    Err(Mismatch { at })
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
        assert!(matches(&s, "@a").is_err());
    }

    #[test]
    fn text_takes_the_rest_and_a_mismatch_says_where() {
        let s = spec(&["<who:word> <what:text>"]);
        let what = matches(&s, "bob  hi   there").map(|m| m.arg("what").to_owned());
        assert_eq!(what, Ok("hi   there".to_owned()));
        assert_eq!(
            matches(&spec(&["set <n:int(0..5)>"]), "set 9").err(),
            Some(Mismatch { at: 4 })
        );
    }

    #[test]
    fn a_syntax_that_is_wrong_is_refused() {
        for bad in ["<a>", "<a:thing>", "Upper", "<a:text> b", "<a:int(2..1)>"] {
            assert!(parse_syntax(bad).is_err(), "{bad}");
        }
    }
}
