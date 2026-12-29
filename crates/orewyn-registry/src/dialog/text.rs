//! The text components of a dialog: the style and events that the registries leave out, and
//! the click actions that a button shares with them.

use serde_json::Value;

use super::actions::SHOW_DIALOG;
use crate::form::{Check, Field, Form, opt, req};
use crate::forms::shared::TEXT as SHARED;

pub(super) const TEXT: Form = SHARED;

pub(super) static OPEN_URL: [Field; 1] = [req("url", &Form::Custom(url))];
pub(super) static COMMAND: [Field; 1] = [req("command", &Form::Custom(command))];
pub(super) static CHANGE_PAGE: [Field; 1] = [req("page", &super::COUNT)];
pub(super) static COPY: [Field; 1] = [req("value", &Form::Str)];
pub(super) static CUSTOM: [Field; 2] = [req("id", &Form::Id), opt("payload", &Form::Anything)];

const CLICK: Form = Form::Dispatch(
    "action",
    &[
        ("open_url", &OPEN_URL),
        ("run_command", &COMMAND),
        ("suggest_command", &COMMAND),
        ("change_page", &CHANGE_PAGE),
        ("copy_to_clipboard", &COPY),
        ("show_dialog", &SHOW_DIALOG),
        ("custom", &CUSTOM),
    ],
);

static SHOW_TEXT: [Field; 1] = [req("value", &SHARED)];
static SHOW_ITEM: [Field; 3] = [
    req("id", &Form::Id),
    opt("count", &Form::Int(1, 99)),
    opt("components", &Form::Map(&Form::Anything)),
];
static SHOW_ENTITY: [Field; 3] = [
    req("id", &Form::Id),
    req("uuid", &Form::Anything),
    opt("name", &SHARED),
];
const HOVER: Form = Form::Dispatch(
    "action",
    &[
        ("show_text", &SHOW_TEXT),
        ("show_item", &SHOW_ITEM),
        ("show_entity", &SHOW_ENTITY),
    ],
);

/// A key that only the text of a dialog has.
fn of_dialog(value: &Value, form: &Form, check: &mut Check<'_>) -> Result<(), String> {
    if check.item.is_none() {
        return Err("only the text of a dialog can have this".into());
    }
    check.value(form, value)
}

pub(crate) fn click(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    of_dialog(value, &CLICK, check)
}

pub(crate) fn hover(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    of_dialog(value, &HOVER, check)?;
    match value.get("id") {
        Some(_) if value.get("action").and_then(Value::as_str) == Some("show_item") => {
            let mut item = value.clone();
            if let Some(map) = item.as_object_mut() {
                map.remove("action");
            }
            check.item.map_or(Ok(()), |known| known(&item))
        }
        _ => Ok(()),
    }
}

pub(crate) fn insertion(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    of_dialog(value, &Form::Str, check)
}

pub(crate) fn font(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    of_dialog(value, &Form::Id, check)
}

pub(crate) fn shadow(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let number = Form::Int(i32::MIN.into(), i32::MAX.into());
    of_dialog(value, &number, check)
}

/// An `http` or `https` address.
fn url(value: &Value, _: &mut Check<'_>) -> Result<(), String> {
    let url = value.as_str().filter(|u| {
        let scheme = u
            .split_once("://")
            .map(|(scheme, _)| scheme.to_ascii_lowercase());
        matches!(scheme.as_deref(), Some("http" | "https")) && !u.contains(char::is_whitespace)
    });
    url.map(drop)
        .ok_or_else(|| format!("`{value}` is no `http` or `https` address"))
}

/// A command as a player can type it.
fn command(value: &Value, _: &mut Check<'_>) -> Result<(), String> {
    let typed = |c: char| c != '§' && c >= ' ' && c != '\u{7f}';
    let command = value.as_str().filter(|s| s.chars().all(typed));
    command
        .map(drop)
        .ok_or_else(|| format!("`{value}` is no command that a player can type"))
}
