//! Checks a decision of a plugin against its manifest and the field it names.

use std::collections::BTreeMap;

use crate::model::{KnownItem, Text, check_png_64x64};
use orewyn_contracts::{DecisionKind, EventDef, FieldDef, FieldType, MergeRule};

use super::wire::{Datum, Decision, Op, Step};

/// Longest MOTD, in characters.
const MAX_MOTD_CHARS: usize = 2048;
/// Longest sample line, in characters.
const MAX_SAMPLE_CHARS: usize = 96;
/// Largest icon, in bytes. The status JSON has a size limit.
const MAX_FAVICON: usize = 12 * 1024;
/// Longest tab list text, in characters.
const MAX_TAB_CHARS: usize = 2048;
/// Longest chat message, in characters: what a client may type.
const MAX_CHAT_CHARS: usize = 256;
/// What a sign and a book hold, as the client's packets may send them.
pub(crate) const MAX_SIGN_LINES: usize = 4;
pub(crate) const MAX_SIGN_CHARS: usize = 384;
pub(crate) const MAX_PAGES: usize = 100;
pub(crate) const MAX_PAGE_CHARS: usize = 1024;
pub(crate) const MAX_TITLE_CHARS: usize = 32;

/// Why a decision was dropped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Reject {
    /// The event has no such field.
    #[error("the event has no field `{0}`")]
    NoField(String),
    /// The manifest does not declare the kind for the field.
    #[error("the manifest does not declare `{kind}` for `{field}`")]
    NotDeclared {
        /// The field.
        field: String,
        /// The kind.
        kind: &'static str,
    },
    /// The field's merge rule does not accept the kind.
    #[error("`{field}` does not accept `{kind}`")]
    NotAccepted {
        /// The field.
        field: String,
        /// The kind.
        kind: &'static str,
    },
    /// The value is not of the field's type.
    #[error("the value does not fit the type of `{0}`")]
    WrongType(String),
    /// The value is over a limit.
    #[error("{0}")]
    Limit(String),
}

fn fits(ty: FieldType, d: &Datum) -> bool {
    matches!(
        (ty, d),
        (FieldType::Text, Datum::Text(_))
            | (FieldType::String, Datum::Str(_))
            | (FieldType::Int, Datum::Int(_))
            | (FieldType::Bytes, Datum::Bytes(_))
            | (FieldType::Entries, Datum::Entry(_))
            | (FieldType::Player, Datum::Player(_))
            | (FieldType::Strings, Datum::Strings(_))
    )
}

/// A hover may only show an item that the data has.
fn items(t: &Text, known: KnownItem<'_>) -> Result<(), Reject> {
    match t.unknown_item(known) {
        Some(id) => Err(Reject::Limit(format!("there is no item `{id}`"))),
        None => Ok(()),
    }
}

fn limits(event: &str, f: &FieldDef, d: &mut Datum) -> Result<(), Reject> {
    match (event, f.name.as_str(), d) {
        ("orewyn:status/ping", "motd", Datum::Text(t)) if t.carried_chars() > MAX_MOTD_CHARS => {
            Err(Reject::Limit(format!(
                "the motd is over {MAX_MOTD_CHARS} characters"
            )))
        }
        ("orewyn:status/ping", "favicon", Datum::Bytes(png)) => match check_png_64x64(png) {
            Ok(()) if png.len() <= MAX_FAVICON => Ok(()),
            Ok(()) => Err(Reject::Limit(format!(
                "the favicon is over {MAX_FAVICON} bytes"
            ))),
            Err(e) => Err(Reject::Limit(format!("the favicon {e}"))),
        },
        ("orewyn:status/ping", "sample", Datum::Entry(e)) => {
            e.name = e.name.chars().take(MAX_SAMPLE_CHARS).collect();
            Ok(())
        }
        ("orewyn:player/join", _, Datum::Text(t)) if t.carried_chars() > MAX_TAB_CHARS => Err(
            Reject::Limit(format!("the text is over {MAX_TAB_CHARS} characters")),
        ),
        ("orewyn:player/chat", "message", Datum::Str(s)) if s.chars().count() > MAX_CHAT_CHARS => {
            Err(Reject::Limit(format!(
                "the message is over {MAX_CHAT_CHARS} characters"
            )))
        }
        ("orewyn:player/chat", "format", Datum::Text(t)) if t.carried_chars() > MAX_TAB_CHARS => {
            Err(Reject::Limit(format!(
                "the format is over {MAX_TAB_CHARS} characters"
            )))
        }
        ("orewyn:player/edit-sign", _, Datum::Strings(lines)) => {
            within("lines", lines, MAX_SIGN_LINES, MAX_SIGN_CHARS)
        }
        ("orewyn:player/edit-book", _, Datum::Strings(pages)) => {
            within("pages", pages, MAX_PAGES, MAX_PAGE_CHARS)
        }
        ("orewyn:player/edit-book", "title", Datum::Str(s))
            if s.chars().count() > MAX_TITLE_CHARS =>
        {
            Err(Reject::Limit(format!(
                "the title is over {MAX_TITLE_CHARS} characters"
            )))
        }
        _ => Ok(()),
    }
}

/// A list of at most `most` strings of at most `chars` characters.
fn within(what: &str, of: &[String], most: usize, chars: usize) -> Result<(), Reject> {
    if of.len() > most || of.iter().any(|s| s.chars().count() > chars) {
        return Err(Reject::Limit(format!(
            "the {what} are over {most} of {chars} characters each"
        )));
    }
    Ok(())
}

/// Checks one decision. `declared` is what the manifest lists for the event,
/// and `known` says which items the data has.
///
/// # Errors
///
/// Why the decision does not count.
pub fn check(
    def: &EventDef,
    declared: &BTreeMap<String, Vec<DecisionKind>>,
    mut d: Decision,
    known: KnownItem<'_>,
) -> Result<Decision, Reject> {
    let f = def
        .field(&d.field)
        .ok_or_else(|| Reject::NoField(d.field.clone()))?;
    let kind = d.op.kind();
    if !declared.get(&d.field).is_some_and(|k| k.contains(&kind)) {
        return Err(Reject::NotDeclared {
            field: d.field,
            kind: kind.as_str(),
        });
    }
    if !f.kinds.contains(&kind) {
        return Err(Reject::NotAccepted {
            field: d.field,
            kind: kind.as_str(),
        });
    }
    let ok = match &mut d.op {
        Op::Allow | Op::Cancel => f.rule == MergeRule::Veto,
        Op::Override(v) | Op::Set(v) | Op::Add(v) | Op::Remove(v) => {
            let ok = fits(f.ty, v);
            if ok {
                if let Datum::Text(t) = v {
                    items(t, known)?;
                }
                limits(&def.id, f, v)?;
            }
            ok
        }
        Op::Modify(_) => f.ty == FieldType::Int,
        Op::Transform(step) => {
            if let Step::Prefix(t) | Step::Suffix(t) | Step::Replace(t) = step {
                items(t, known)?;
            }
            f.ty == FieldType::Text
        }
    };
    if ok {
        Ok(d)
    } else {
        Err(Reject::WrongType(d.field))
    }
}
