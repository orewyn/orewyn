//! Which selectors of a text component a client reads, also those that orewyn does not
//! apply.

use super::parse::{full_type, read};
use crate::model::is_identifier;
use crate::wire::snbt;

/// Whether a client reads the text as the selector of a component: a selector, also with an
/// option that orewyn does not apply, or a player's name or UUID.
#[must_use]
pub fn readable(word: &str) -> bool {
    if word.starts_with('@') {
        return read(word, true).is_ok();
    }
    let quoted = |q| word.len() > 1 && word.starts_with(q) && word.ends_with(q);
    let bare = |b: u8| b.is_ascii_alphanumeric() || b"_.+-".contains(&b);
    let name = if quoted('"') || quoted('\'') {
        word.get(1..word.len() - 1).unwrap_or_default()
    } else if word.bytes().all(bare) {
        word
    } else {
        return false;
    };
    // A UUID in its text form is as long as 36.
    (1..=16).contains(&name.len()) || (name.len() == 36 && name.split('-').count() == 5)
}

/// Whether vanilla reads the value of an option that orewyn does not apply.
pub(super) fn unapplied(key: &str, value: &str) -> Option<bool> {
    let value = value.strip_prefix('!').unwrap_or(value).trim_start();
    Some(match key {
        "nbt" => snbt::parse(value).is_ok(),
        "advancements" => value.starts_with('{') && value.ends_with('}'),
        "predicate" => is_identifier(&full_type(value)),
        _ => return None,
    })
}
