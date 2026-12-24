//! 1.21.5: `hoverEvent` and `clickEvent` become `hover_event` and `click_event`, with
//! one set of fields for each action.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::text;
use crate::storage::upgrade::block_entities::util::{int_at, rename_key, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4292, "hover and click events")
};

fn component(c: &mut NbtCompound) {
    if let Some(Nbt::Compound(mut hover)) = c.remove("hoverEvent") {
        hover_event(&mut hover);
        c.insert("hover_event", Nbt::Compound(hover));
    }
    if let Some(Nbt::Compound(mut click)) = c.remove("clickEvent")
        && click_event(&mut click)
    {
        c.insert("click_event", Nbt::Compound(click));
    }
}

fn hover_event(c: &mut NbtCompound) {
    match str_at(c, "action") {
        Some("show_text") => rename_key(c, "contents", "value"),
        Some("show_item") => match c.remove("contents") {
            Some(Nbt::String(id)) => c.insert("id", text_tag(id)),
            Some(Nbt::Compound(item)) => copy(c, &item, &[("id", "id"), ("count", "count")]),
            _ => {}
        },
        Some("show_entity") => {
            if let Some(Nbt::Compound(entity)) = c.remove("contents") {
                let keys = [("id", "uuid"), ("type", "id"), ("name", "name")];
                copy(c, &entity, &keys);
            }
        }
        _ => {}
    }
}

fn copy(to: &mut NbtCompound, from: &NbtCompound, keys: &[(&str, &str)]) {
    for (old, new) in keys {
        if let Some(value) = from.get(old) {
            to.insert(*new, value.clone());
        }
    }
    if let Some(components) = from.get("components") {
        to.insert("components", components.clone());
    }
}

/// Rewrites a click event; `false` drops one that is not valid.
fn click_event(c: &mut NbtCompound) -> bool {
    let value = str_at(c, "value").map(ToOwned::to_owned);
    let chat = |v: &str| v.chars().all(|ch| ch != '§' && ch >= ' ' && ch != '\x7f');
    match str_at(c, "action") {
        Some("open_url") => {
            let web = value.as_deref().is_some_and(|v| {
                let scheme = v.split_once(':').map(|(s, _)| s.to_ascii_lowercase());
                matches!(scheme.as_deref(), Some("http" | "https"))
            });
            rename_key(c, "value", "url");
            web
        }
        Some("open_file") => {
            rename_key(c, "value", "path");
            true
        }
        Some("run_command" | "suggest_command") => {
            rename_key(c, "value", "command");
            str_at(c, "command").is_some_and(chat)
        }
        Some("change_page") => {
            let page = value
                .and_then(|v| v.parse().ok())
                .or_else(|| int_at(c, "value"));
            c.remove("value");
            c.insert("page", Nbt::Int(page.unwrap_or(1).max(1)));
            true
        }
        _ => true,
    }
}

fn walk(tag: &mut Nbt) {
    text::each_component(tag, component);
}

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    text::block_entity(c, &mut walk)
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    text::item(c, &mut walk)
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
pub(crate) fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if let Some(name) = c.get_mut("CustomName") {
        walk(name);
    }
    Ok(())
}
