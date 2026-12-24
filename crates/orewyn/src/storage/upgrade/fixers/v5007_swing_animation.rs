//! `swing_animation` is split into an attack and an interact animation.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{list, list_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(5007, "swing animation components")
};

const OLD: &str = "minecraft:swing_animation";
const NEW: [&str; 2] = ["minecraft:attack_animation", "minecraft:interact_animation"];

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        if let Some(value) = m.remove(OLD) {
            for name in NEW {
                m.insert(name, value.clone());
            }
        }
        child(m, "minecraft:tooltip_display", |display| {
            let Some(hidden) = list_at(display, "hidden_components") else {
                return Ok(());
            };
            let hidden: Vec<Nbt> = hidden
                .iter()
                .flat_map(|h| match h.as_str() {
                    Some(OLD) => NEW.iter().map(|n| text_tag(*n)).collect(),
                    _ => vec![h.clone()],
                })
                .collect();
            display.insert("hidden_components", list(hidden));
            Ok(())
        })
    })
}
