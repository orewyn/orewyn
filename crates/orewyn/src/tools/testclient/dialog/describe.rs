//! What a shown dialog holds, as a test reads it.

use crate::protocol::{Nbt, NbtCompound, TextComponent};

use crate::tools::testclient::dialog::{ShownDialog, buttons, entries, string, target};
use crate::tools::testclient::markup::markup;

fn text(nbt: Option<&Nbt>) -> String {
    nbt.and_then(|n| TextComponent::from_nbt(n.clone()).ok())
        .map(|t| markup(&t))
        .unwrap_or_default()
}

fn number(entry: &NbtCompound, name: &str) -> Option<i32> {
    match entry.get(name)? {
        Nbt::Byte(v) => Some((*v).into()),
        Nbt::Int(v) => Some(*v),
        _ => None,
    }
}

fn settings(dialog: &NbtCompound) -> String {
    let off = |name| number(dialog, name) == Some(0);
    let after = string(dialog, "after_action");
    [
        off("can_close_with_escape").then(|| "no-escape".to_owned()),
        off("pause").then(|| "no-pause".to_owned()),
        (!matches!(after.as_str(), "" | "close")).then(|| format!("after={after}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ")
}

fn body(part: &NbtCompound) -> String {
    let Some(item) = part.get("item").and_then(Nbt::as_compound) else {
        return text(part.get("contents"));
    };
    let description = part.get("description").and_then(Nbt::as_compound);
    format!(
        "{} x{} {}",
        string(item, "id"),
        number(item, "count").unwrap_or(1),
        text(description.and_then(|d| d.get("contents")))
    )
}

fn input(input: &NbtCompound) -> (String, String) {
    let mut kind = string(input, "type");
    if let Some(lines) = input.get("multiline").and_then(Nbt::as_compound) {
        let shown = |name| number(lines, name).unwrap_or(0);
        kind = format!(
            "{kind} multiline {} {}",
            shown("max_lines"),
            shown("height")
        );
    }
    (string(input, "key"), kind)
}

fn action(button: &NbtCompound) -> String {
    let Some(action) = button.get("action").and_then(Nbt::as_compound) else {
        return "nothing".to_owned();
    };
    let kind = string(action, "type").replace("minecraft:", "");
    if kind == "dynamic/custom" {
        return "answer".to_owned();
    }
    let value = ["url", "value", "command", "template"]
        .into_iter()
        .map(|name| string(action, name))
        .collect::<String>();
    format!("{kind} {value}").trim_end().to_owned()
}

/// A dialog of its NBT.
pub(super) fn shown(dialog: &Nbt) -> ShownDialog {
    let Some(compound) = dialog.as_compound() else {
        return ShownDialog::default();
    };
    let listed = entries(dialog, "dialogs").map(|d| shown(&Nbt::Compound(d.clone())));
    let behind = buttons(dialog).into_iter().filter_map(target).map(shown);
    ShownDialog {
        kind: string(compound, "type").replace("minecraft:", ""),
        title: text(compound.get("title")),
        external_title: text(compound.get("external_title")),
        settings: settings(compound),
        body: entries(dialog, "body").map(body).collect(),
        inputs: entries(dialog, "inputs").map(input).collect(),
        buttons: buttons(dialog)
            .into_iter()
            .map(|b| text(b.get("label")))
            .collect(),
        actions: buttons(dialog).into_iter().map(action).collect(),
        dialogs: listed.chain(behind).collect(),
    }
}
