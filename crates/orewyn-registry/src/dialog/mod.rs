//! The form of a dialog, as the client's codec of the game version reads it
//! ([ADR-2859](../../../docs/adr/ADR-2859-plugins-write-out-loot-data-and-dialogs.md)). A
//! client that cannot read a dialog disconnects, so one that a plugin writes out is checked
//! before it is sent. The dialogs that it names by ID are not: the reader of the packs finds
//! them.

mod actions;
mod inputs;
pub(crate) mod text;

use serde_json::Value;

use crate::Known;
use crate::form::{Check, Field, Form, id, opt, req};
use actions::{ACTIONS, BUTTON};
use inputs::INPUTS;
use text::TEXT;

/// What tells that an item of a dialog is one that the client reads.
pub type ItemCheck<'a> = &'a dyn Fn(&Value) -> Result<(), String>;

/// A boolean, which NBT writes as 0 or 1.
pub(super) const FLAG: Form = Form::Either(&[&Form::Int(0, 1), &Form::Bool]);
pub(super) const WIDTH: Form = Form::Int(1, 1024);
pub(super) const COUNT: Form = Form::Int(1, i32::MAX as i64);
const BOX: Form = Form::Int(1, 256);

static PLAIN: [Field; 2] = [req("contents", &TEXT), opt("width", &WIDTH)];
static ITEM: [Field; 6] = [
    req("item", &Form::Custom(item)),
    opt(
        "description",
        &Form::Either(&[&Form::Object(&PLAIN), &TEXT]),
    ),
    opt("show_decorations", &FLAG),
    opt("show_tooltip", &FLAG),
    opt("width", &BOX),
    opt("height", &BOX),
];
const BODY: Form = Form::Dispatch("type", &[("plain_message", &PLAIN), ("item", &ITEM)]);

fn item(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    check.item.map_or(Ok(()), |known| known(value))
}

fn bodies(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let form = if value.is_array() {
        Form::List(&BODY)
    } else {
        BODY
    };
    check.value(&form, value)
}

/// The keys of every type of dialog, then its own.
macro_rules! dialog {
    ($($field:expr),* $(,)?) => {
        &[
            req("title", &TEXT),
            opt("external_title", &TEXT),
            opt("can_close_with_escape", &FLAG),
            opt("pause", &FLAG),
            opt("after_action", &Form::Word(&["close", "none", "wait_for_response"])),
            opt("body", &Form::Custom(bodies)),
            opt("inputs", &INPUTS),
            $($field),*
        ]
    };
}

const DIALOG: Form = Form::Dispatch(
    "type",
    &[
        ("notice", dialog![opt("action", &BUTTON)]),
        (
            "confirmation",
            dialog![req("yes", &BUTTON), req("no", &BUTTON)],
        ),
        (
            "multi_action",
            dialog![
                req("actions", &ACTIONS),
                opt("exit_action", &BUTTON),
                opt("columns", &COUNT),
            ],
        ),
        (
            "server_links",
            dialog![
                opt("exit_action", &BUTTON),
                opt("columns", &COUNT),
                opt("button_width", &WIDTH),
            ],
        ),
        (
            "dialog_list",
            dialog![
                req("dialogs", &Form::Custom(listed)),
                opt("exit_action", &BUTTON),
                opt("columns", &COUNT),
                opt("button_width", &WIDTH),
            ],
        ),
    ],
);

/// A dialog where another names it: an ID or the dialog itself.
pub(super) fn named(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    if value.is_string() {
        return id(value).map(drop);
    }
    dialog(value, check)
}

/// The entries of a list: an ID, a `#tag`, a dialog, or a list of IDs and dialogs.
fn listed(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    match value {
        Value::String(s) if s.starts_with('#') => Ok(()),
        Value::Array(items) => items.iter().try_for_each(|v| named(v, check)),
        one => named(one, check),
    }
}

fn dialog(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    check.value(&DIALOG, value)?;
    let off = |key: &str| {
        let flag = value.get(key);
        flag.is_some_and(|f| f == &Value::from(false) || f == &Value::from(0))
    };
    // A dialog pauses unless it says no, and one that stays open cannot.
    if value.get("after_action").and_then(Value::as_str) == Some("none") && !off("pause") {
        return Err("a dialog with `after_action` `none` needs `pause` `false`".into());
    }
    Ok(())
}

/// Nothing is known by name: a dialog names its entries by ID, which the reader looks up.
struct Nothing;

impl Known for Nothing {
    fn entry(&self, _: &str, _: &str) -> bool {
        false
    }
    fn tag(&self, _: &str, _: &str) -> bool {
        false
    }
    fn property(&self, _: &str, _: &str, _: &str) -> bool {
        false
    }
}

/// Checks a dialog that is written out. `item` checks each item that it shows.
///
/// # Errors
///
/// Names the key that the client cannot read and why.
pub fn check_dialog(value: &Value, item: ItemCheck<'_>) -> Result<(), String> {
    let mut check = Check::new(&Nothing);
    check.item = Some(item);
    dialog(value, &mut check)
}

#[cfg(test)]
mod tests;
