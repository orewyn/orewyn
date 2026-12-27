//! The name of an entity that a selector finds, with what vanilla lets a reader do with it.

use uuid::Uuid;

use crate::wire::{Nbt, NbtCompound};

/// An entity that a selector finds, as far as its name tells a reader about it.
#[derive(Debug, Clone)]
pub struct Shown {
    /// Its own name, or nothing where a client has the words for its kind.
    pub name: Option<String>,
    /// Its kind without the namespace and its UUID; `None` if it has no hover.
    pub entity: Option<(&'static str, Uuid)>,
}

impl Shown {
    pub(super) fn component(&self) -> NbtCompound {
        let kind = self.entity.map_or("", |e| e.0);
        let words = match &self.name {
            Some(name) => ("text", name.clone()),
            None => ("translate", format!("entity.minecraft.{kind}")),
        };
        let name = NbtCompound::new().with(words.0, Nbt::String(words.1));
        let Some((kind, uuid)) = self.entity else {
            return name;
        };
        let parts: Vec<i32> = uuid
            .as_bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| i32::from_be_bytes(*c))
            .collect();
        let hover = NbtCompound::new()
            .with("action", string("show_entity"))
            .with("id", Nbt::String(format!("minecraft:{kind}")))
            .with("uuid", Nbt::IntArray(parts))
            .with("name", Nbt::Compound(name.clone()));
        let player = self.name.as_ref().filter(|_| kind == "player");
        let insertion = player.map_or_else(|| uuid.to_string(), Clone::clone);
        let mut shown = name
            .with("insertion", Nbt::String(insertion))
            .with("hover_event", Nbt::Compound(hover));
        if let Some(player) = player {
            let click = NbtCompound::new()
                .with("action", string("suggest_command"))
                .with("command", Nbt::String(format!("/tell {player} ")));
            shown.insert("click_event", Nbt::Compound(click));
        }
        shown
    }
}

fn string(value: &str) -> Nbt {
    Nbt::String(value.to_owned())
}
