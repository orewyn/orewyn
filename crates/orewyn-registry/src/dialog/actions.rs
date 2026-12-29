//! The buttons of a dialog and what they do.

use serde_json::Value;

use super::{WIDTH, named, text};
use crate::form::{Check, Field, Form, opt, req};
use text::TEXT;

static TEMPLATE: [Field; 1] = [req("template", &Form::Custom(template))];
static CUSTOM_ALL: [Field; 2] = [
    req("id", &Form::Id),
    opt("additions", &Form::Map(&Form::Anything)),
];
pub(super) static SHOW_DIALOG: [Field; 1] = [req("dialog", &Form::Custom(named))];

const ACTION: Form = Form::Dispatch(
    "type",
    &[
        ("open_url", &text::OPEN_URL),
        ("run_command", &text::COMMAND),
        ("suggest_command", &text::COMMAND),
        ("change_page", &text::CHANGE_PAGE),
        ("copy_to_clipboard", &text::COPY),
        ("show_dialog", &SHOW_DIALOG),
        ("custom", &text::CUSTOM),
        ("dynamic/run_command", &TEMPLATE),
        ("dynamic/custom", &CUSTOM_ALL),
    ],
);

static BUTTON_FIELDS: [Field; 4] = [
    req("label", &TEXT),
    opt("tooltip", &TEXT),
    opt("width", &WIDTH),
    opt("action", &ACTION),
];
pub(super) const BUTTON: Form = Form::Object(&BUTTON_FIELDS);
pub(super) const ACTIONS: Form = Form::Custom(actions);

fn actions(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    if value.as_array().is_some_and(Vec::is_empty) {
        return Err("expected a button or more".into());
    }
    check.value(&Form::List(&BUTTON), value)
}

/// Whether `name` can be a variable of a template.
pub(super) fn variable(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// A command with `$(key)` where the value of an input goes, one or more of them.
fn template(value: &Value, _: &mut Check<'_>) -> Result<(), String> {
    let text = value.as_str().ok_or("expected a string")?;
    let mut found = text.split("$(").skip(1).peekable();
    if found.peek().is_none() {
        return Err("a template has no `$(key)`".into());
    }
    found.try_for_each(|part| {
        let name = part.split_once(')').map(|(name, _)| name);
        name.filter(|name| variable(name))
            .map(drop)
            .ok_or_else(|| "a template has a `$(` that names no input".to_owned())
    })
}
