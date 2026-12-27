//! `click_event` and `hover_event`.

mod url;

use crate::protocol::Nbt;

use super::super::super::registries::Registries;
use super::super::super::table;
use super::super::super::values::entries;
use super::super::Shape::{self, Check, Entry, Fields, Identifier, Number, Text, Within};
use super::{COMPONENT, dispatch};

/// Vanilla also has `open_file`, which it does not read from data.
const CLICKS: [(&str, Shape); 7] = [
    ("open_url", Fields(&[("url", true, Check(url::web))])),
    (
        "run_command",
        Fields(&[("command", true, Check(chat_string))]),
    ),
    (
        "suggest_command",
        Fields(&[("command", true, Check(chat_string))]),
    ),
    ("show_dialog", Fields(&[("dialog", true, Check(dialog))])),
    (
        "change_page",
        Fields(&[("page", true, Within(1.0, 2_147_483_647.0))]),
    ),
    ("copy_to_clipboard", Fields(&[("value", true, Text)])),
    ("custom", Fields(&[("id", true, Identifier)])),
];

const HOVERS: [(&str, Shape); 3] = [
    ("show_text", Fields(&[("value", true, COMPONENT)])),
    (
        "show_item",
        Fields(&[
            ("id", true, Check(item_id)),
            ("count", false, Within(1.0, 99.0)),
            ("components", false, Check(item_components)),
        ]),
    ),
    (
        "show_entity",
        Fields(&[
            ("id", true, Entry("entity_type")),
            ("uuid", true, Check(uuid)),
            ("name", false, COMPONENT),
        ]),
    ),
];

/// An event is a compound that names its action.
fn event(nbt: &Nbt, actions: &[(&str, Shape)], regs: &Registries) -> bool {
    nbt.as_compound().is_some_and(|c| c.get("action").is_some())
        && dispatch(nbt, "action", actions, regs)
}

pub(super) fn click(nbt: &Nbt, regs: &Registries) -> bool {
    event(nbt, &CLICKS, regs)
}

pub(super) fn hover(nbt: &Nbt, regs: &Registries) -> bool {
    event(nbt, &HOVERS, regs)
}

/// No control characters and no `§`.
fn chat_string(nbt: &Nbt, _: &Registries) -> bool {
    nbt.as_str().is_some_and(|s| {
        s.chars()
            .all(|c| c >= ' ' && c != '\u{7f}' && c != '\u{a7}')
    })
}

/// A dialog of a registry, or one written out.
/// ponytail: one written out is checked for its type and title only; upgrade to the
/// dialog codec when the instance has one that reads saved dialogs.
fn dialog(nbt: &Nbt, regs: &Registries) -> bool {
    const INLINE: Shape = Fields(&[
        ("type", true, Entry("dialog_type")),
        ("title", true, COMPONENT),
    ]);
    match nbt.as_str() {
        Some(name) => regs.id("dialog", name).is_some(),
        None => INLINE.passes(nbt, regs),
    }
}

fn item_id(nbt: &Nbt, regs: &Registries) -> bool {
    nbt.as_str()
        .is_some_and(|name| regs.id("item", name).is_some_and(|id| id != 0))
}

/// Every component of the item that a hover shows, each as strict as on a stack.
fn item_components(nbt: &Nbt, regs: &Registries) -> bool {
    let known = |name: &str| regs.id("data_component_type", name).is_some();
    nbt.as_compound().is_some_and(|c| {
        c.iter().all(|(key, value)| {
            let removed = key.strip_prefix('!');
            let name = full(removed.unwrap_or(key));
            if !known(&name) || table::NEVER_SAVED.contains(&name.as_str()) {
                return false;
            }
            match removed {
                Some(_) => value.as_compound().is_some(),
                None => !table::has_form(&name) || table::load(&name, value, regs).is_some(),
            }
        })
    })
}

fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

/// Four whole numbers, or the text form.
fn uuid(nbt: &Nbt, regs: &Registries) -> bool {
    let hex = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_hexdigit());
    match nbt.as_str() {
        Some(text) => text.len() <= 36 && text.split('-').count() == 5 && text.split('-').all(hex),
        None => entries(nbt)
            .is_some_and(|parts| parts.len() == 4 && parts.iter().all(|p| Number.passes(p, regs))),
    }
}
