//! A word filter for every text that a player types.
//!
//! - `#[orewyn::moderate]` is one handler for chat, commands, signs, books, item names and the
//!   text that other plugins ask for. Orewyn asks it before anything shows the text.
//! - A text that can be replaced gets stars in place of each word; any other is refused.
//! - The check is required: while it traps or is late, the text goes nowhere.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

/// The plugin. Its state lives in this struct; it must be `Default`.
#[orewyn::plugin]
struct WordFilter;

#[orewyn::handlers]
impl WordFilter {
    #[orewyn::moderate]
    fn check(&mut self, ctx: &mut Ctx, typed: &TypedText) -> Verdict {
        // A list of the settings arrives with its items separated by commas.
        let words = ctx.setting("words").unwrap_or_default();
        let censored: Vec<String> = typed.texts.iter().map(|t| censor(t, &words)).collect();
        if censored == typed.texts {
            return Verdict::Allow;
        }
        match typed.kind {
            TextKind::Chat | TextKind::Sign | TextKind::Book | TextKind::ItemName => {
                Verdict::Replace(censored)
            }
            // Every other kind, and each that a later version adds.
            _ => Verdict::refuse("That text has a word that is not allowed here."),
        }
    }
}

/// `text` with one star for each byte of every word of the list.
fn censor(text: &str, words: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = text.to_owned();
    for word in words.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        // ASCII case leaves every byte where it was, so the ranges of `lower` hold in `out`.
        for (at, _) in lower.match_indices(&word.to_ascii_lowercase()) {
            out.replace_range(at..at + word.len(), &"*".repeat(word.len()));
        }
    }
    out
}
