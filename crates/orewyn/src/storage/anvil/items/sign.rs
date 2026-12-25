//! The block entity of a sign, under vanilla's keys.

use super::{VanillaContainers, decode};
use crate::model::{SignClick, SignClicks, SignEdit, SignFace, SignFormat, SignState};
use crate::wire::{Encode as _, Nbt, NbtCompound, NbtList, snbt};

const FACES: [&str; 2] = ["front_text", "back_text"];
const LINES: usize = 4;

/// The plain text of a line, or `None` for a component that is not plain.
fn plain(line: &Nbt) -> Option<&str> {
    match line {
        Nbt::String(s) => Some(s),
        Nbt::Compound(c) => c.get("text").and_then(Nbt::as_str),
        _ => None,
    }
}

fn blank_face() -> NbtCompound {
    let lines = vec![Nbt::String(String::new()); LINES];
    NbtCompound::default()
        .with(
            "messages",
            Nbt::List(NbtList::new(lines).unwrap_or_default()),
        )
        .with("color", Nbt::String("black".to_owned()))
        .with("has_glowing_text", Nbt::Byte(0))
}

/// A face with every key, as vanilla leaves out those at their default.
fn face_of(c: &NbtCompound, front: bool) -> NbtCompound {
    let mut face = match c.get(FACES[usize::from(!front)]) {
        Some(Nbt::Compound(face)) => face.clone(),
        _ => NbtCompound::default(),
    };
    for (key, value) in blank_face().iter() {
        if face.get(key).is_none() {
            face.insert(key, value.clone());
        }
    }
    face
}

fn messages(face: &NbtCompound) -> Vec<Nbt> {
    let mut lines: Vec<Nbt> = match face.get("messages") {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    lines.resize(LINES, Nbt::String(String::new()));
    lines
}

/// A list holds one kind of tag, so beside a compound every plain string becomes one.
fn list(mut lines: Vec<Nbt>) -> NbtList {
    if lines.iter().any(|l| matches!(l, Nbt::Compound(_))) {
        for line in &mut lines {
            if let Nbt::String(text) = line {
                let text = Nbt::String(std::mem::take(text));
                *line = Nbt::Compound(NbtCompound::default().with("text", text));
            }
        }
    }
    NbtList::new(lines).unwrap_or_default()
}

/// The click event of a line, if a sign acts on it. As vanilla, only the style of the
/// whole line counts, not that of a part of it; a list's first part is the line.
fn click(line: &Nbt) -> Option<SignClick> {
    let line = match line {
        Nbt::List(parts) => parts.items().first()?,
        line => line,
    };
    let event = line.as_compound()?.get("click_event")?.as_compound()?;
    let text = |key| event.get(key).and_then(Nbt::as_str).map(str::to_owned);
    match event.get("action").and_then(Nbt::as_str)? {
        "run_command" => text("command").map(SignClick::Command),
        "show_dialog" => match event.get("dialog")? {
            Nbt::String(id) => Some(SignClick::Dialog(id.clone())),
            dialog @ Nbt::Compound(_) => {
                let mut bytes = Vec::new();
                dialog.encode(&mut bytes);
                Some(SignClick::InlineDialog(bytes))
            }
            _ => None,
        },
        "custom" => Some(SignClick::Custom {
            id: text("id")?,
            payload: event.get("payload").map(snbt::write),
        }),
        _ => None,
    }
}

/// The line `old` with the text `new`, in the same style.
fn rewritten(old: &Nbt, new: &str) -> Nbt {
    let text = Nbt::String(new.to_owned());
    match old {
        Nbt::Compound(c) if c.iter().any(|(key, _)| key != "text") => {
            let mut c = c.clone();
            c.insert("text", text);
            Nbt::Compound(c)
        }
        _ => text,
    }
}

impl SignFormat for VanillaContainers {
    fn sign_state(&self, nbt: &[u8]) -> SignState {
        let c = decode(nbt);
        SignState {
            waxed: matches!(c.get("is_waxed"), Some(Nbt::Byte(v)) if *v != 0),
            faces: [true, false].map(|front| {
                let lines = messages(&face_of(&c, front));
                SignFace {
                    written: lines.iter().any(|l| plain(l) != Some("")),
                    editable: lines.iter().all(|l| plain(l).is_some()),
                }
            }),
        }
    }

    fn sign_clicks(&self, nbt: &[u8], front: bool) -> SignClicks {
        let c = decode(nbt);
        let lines = messages(&face_of(&c, front));
        SignClicks {
            clicks: lines.iter().filter_map(click).collect(),
            allowed: matches!(c.get("allow_op_features"), Some(Nbt::Byte(v)) if *v != 0),
        }
    }

    fn edit_sign(&self, old: &[u8], block_entity: &str, edit: &SignEdit) -> Option<Vec<u8>> {
        let mut c = decode(old);
        c.insert("id", Nbt::String(block_entity.to_owned()));
        for front in [true, false] {
            let face = face_of(&c, front);
            c.insert(FACES[usize::from(!front)], Nbt::Compound(face));
        }
        if c.get("is_waxed").is_none() {
            c.insert("is_waxed", Nbt::Byte(0));
        }
        let before = c.clone();
        match edit {
            SignEdit::Lines { front, lines } => {
                let mut face = face_of(&c, *front);
                let old = messages(&face);
                let new = old.iter().zip(lines).map(|(o, n)| rewritten(o, n));
                let new = list(new.collect());
                face.insert("messages", Nbt::List(new));
                c.insert(FACES[usize::from(!*front)], Nbt::Compound(face));
            }
            SignEdit::Dye { front, color } => {
                let face = face_of(&c, *front).with("color", Nbt::String(color.clone()));
                c.insert(FACES[usize::from(!*front)], Nbt::Compound(face));
            }
            SignEdit::Glow { front, on } => {
                let face = face_of(&c, *front).with("has_glowing_text", Nbt::Byte((*on).into()));
                c.insert(FACES[usize::from(!*front)], Nbt::Compound(face));
            }
            SignEdit::Wax => c.insert("is_waxed", Nbt::Byte(1)),
        }
        // A sign without a block entity gets one whatever the edit.
        (old.is_empty() || c != before).then(|| {
            let mut out = Vec::new();
            c.encode(&mut out);
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Nbt, NbtCompound, VanillaContainers};
    use crate::model::{SignEdit, SignFormat};
    use crate::wire::Encode as _;

    #[test]
    fn keys_left_out_at_their_default_are_no_change_and_a_missing_entity_is_made() {
        let ink = SignEdit::Glow {
            front: true,
            on: false,
        };
        let mut bare = Vec::new();
        NbtCompound::default()
            .with("id", Nbt::String("minecraft:sign".to_owned()))
            .encode(&mut bare);
        assert_eq!(
            VanillaContainers.edit_sign(&bare, "minecraft:sign", &ink),
            None
        );
        let made = VanillaContainers.edit_sign(&[], "minecraft:sign", &ink);
        assert!(made.is_some());
    }
}
