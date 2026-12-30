//! The built-in commands that tests run. They leave Orewyn, so a test arranges its scene
//! with `common::scene` ([orewyn#3419](https://github.com/orewyn/orewyn/issues/3419)).

use proc_macro2::{Literal, TokenStream, TokenTree};

use super::count::sum;

/// The table of the vanilla audit, which names every command.
const AUDIT: &str = include_str!("../../audit/commands.txt");

/// Whether a file holds tests or what they run.
pub(super) fn arranges_tests(path: &str) -> bool {
    path.starts_with("test/plugins/")
        || path.starts_with("crates/orewyn/src/tools/harness/")
        || (path.starts_with("crates/") && path.contains("/tests/"))
}

/// Commands that are also words that a message starts with.
const WORDS: &str = "clear damage data function help item list loot me msg place reload return \
    say stop tag team test tick time title w";

/// The calls that run a line.
const RUNS: [&str; 3] = ["command", "console", "run"];

/// The text literals that are a line of a built-in command with arguments. A command that
/// is also a word counts only where a call runs it.
// ponytail: a command without arguments, such as `stop`, is not counted, and neither is a
// line of a word in a table of lines; count by the type of a line when tests have one.
pub(super) fn uses(tokens: TokenStream) -> usize {
    sum(tokens, &|rest| match rest {
        [TokenTree::Literal(literal), ..] => {
            usize::from(command(literal).is_some_and(|name| !is_word(name)))
        }
        [TokenTree::Ident(call), TokenTree::Group(arguments), ..]
            if RUNS.iter().any(|run| call == run) =>
        {
            let line = first_literal(arguments.stream());
            usize::from(line.and_then(|line| command(&line)).is_some_and(is_word))
        }
        _ => 0,
    })
}

fn is_word(name: &str) -> bool {
    WORDS.split_whitespace().any(|word| word == name)
}

/// The first literal of the tokens, also inside a `format!`.
fn first_literal(tokens: TokenStream) -> Option<Literal> {
    tokens.into_iter().find_map(|token| match token {
        TokenTree::Literal(literal) => Some(literal),
        TokenTree::Group(group) => first_literal(group.stream()),
        _ => None,
    })
}

/// The command that the text of a literal starts with, before a space.
fn command(literal: &Literal) -> Option<&'static str> {
    let source = literal.to_string();
    let text = source.trim_start_matches(['r', '#']).strip_prefix('"')?;
    let text = text.strip_prefix('/').unwrap_or(text);
    let (first, _) = text.split_once(' ')?;
    names().find(|name| *name == first)
}

/// Every command of the audit but `version`, which stays.
fn names() -> impl Iterator<Item = &'static str> {
    AUDIT
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('|'))
        .flat_map(|(entries, _)| entries.split_whitespace())
        .filter(|name| *name != "version")
}
