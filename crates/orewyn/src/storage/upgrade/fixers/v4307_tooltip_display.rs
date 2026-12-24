//! 1.21.5: the `show_in_tooltip` flags of components move to
//! `minecraft:tooltip_display`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{bool_tag, compound, flag_at, list, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(4307, "tooltip display component")
};

/// The components with a flag, and the field that is all that stays of them.
const FLAGGED: &[(&str, Option<&str>)] = &[
    ("minecraft:can_place_on", Some("predicates")),
    ("minecraft:can_break", Some("predicates")),
    ("minecraft:trim", None),
    ("minecraft:unbreakable", None),
    ("minecraft:dyed_color", Some("rgb")),
    ("minecraft:attribute_modifiers", Some("modifiers")),
    ("minecraft:enchantments", Some("levels")),
    ("minecraft:stored_enchantments", Some("levels")),
    ("minecraft:jukebox_playable", Some("song")),
];

/// What `minecraft:hide_additional_tooltip` hid.
const ADDITIONAL: &str = "banner_patterns bees block_entity_data block_state bundle_contents \
    charged_projectiles container container_loot firework_explosion fireworks instrument map_id \
    painting/variant pot_decorations potion_contents tropical_fish/pattern written_book_content";

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        fix(m);
        Ok(())
    })
}

fn fix(m: &mut NbtCompound) {
    let mut hidden = Vec::new();
    for (component, field) in FLAGGED {
        let Some(Nbt::Compound(mut value)) = m.get(component).cloned() else {
            continue;
        };
        if flag_at(&value, "show_in_tooltip") == Some(false) {
            hidden.push((*component).to_owned());
        }
        value.remove("show_in_tooltip");
        let kept = field.and_then(|f| value.get(f).cloned());
        m.insert(*component, kept.unwrap_or(Nbt::Compound(value)));
    }
    let hide_all = m.remove("minecraft:hide_tooltip").is_some();
    if m.remove("minecraft:hide_additional_tooltip").is_some() {
        for name in ADDITIONAL.split_whitespace() {
            let component = format!("minecraft:{name}");
            if m.get(&component).is_some() && !hidden.contains(&component) {
                hidden.push(component);
            }
        }
    }
    if hide_all || !hidden.is_empty() {
        let hidden = hidden.into_iter().map(text_tag).collect();
        let display = compound([
            ("hide_tooltip", bool_tag(hide_all)),
            ("hidden_components", list(hidden)),
        ]);
        m.insert("minecraft:tooltip_display", display);
    }
}
