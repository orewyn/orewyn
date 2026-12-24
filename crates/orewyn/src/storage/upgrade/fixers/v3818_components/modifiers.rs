//! Unbreakable, enchantments, trim, attribute modifiers, and what `HideFlags` hid.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    bool_tag, compound, flag_at, int_at, list, str_at, text_tag,
};

use super::{Stack, display};

pub(super) fn fix(stack: &mut Stack, hide: impl Fn(i64) -> bool) {
    unbreakable(stack, hide(4));
    enchantments(stack, "Enchantments", "minecraft:enchantments", hide(1));
    if stack.is(&["minecraft:enchanted_book"]) {
        let component = "minecraft:stored_enchantments";
        enchantments(stack, "StoredEnchantments", component, hide(32));
    }
    display::display(stack, hide(64));
    display::adventure(stack, "CanDestroy", "minecraft:can_break", hide(8));
    display::adventure(stack, "CanPlaceOn", "minecraft:can_place_on", hide(16));
    attributes(stack, hide(2));
    if let Some(mut trim) = stack.take("Trim") {
        if hide(128)
            && let Nbt::Compound(c) = &mut trim
        {
            c.insert("show_in_tooltip", bool_tag(false));
        }
        stack.set("minecraft:trim", trim);
    }
    if hide(32) {
        stack.set("minecraft:hide_additional_tooltip", compound([]));
    }
}

fn unbreakable(stack: &mut Stack, hide: bool) {
    if flag_at(&stack.tag, "Unbreakable") == Some(true) {
        let mut out = NbtCompound::new();
        if hide {
            out.insert("show_in_tooltip", bool_tag(false));
        }
        stack.set("minecraft:unbreakable", Nbt::Compound(out));
    }
    stack.take("Unbreakable");
}

/// A list of `{id, lvl}` as a map of levels. An empty list still made the item glint.
fn enchantments(stack: &mut Stack, key: &str, component: &str, hide: bool) {
    let Some(tag) = stack.take(key) else {
        if hide {
            stack.set(component, levels(NbtCompound::new(), true));
        }
        return;
    };
    let mut out = NbtCompound::new();
    if let Nbt::List(list) = &tag {
        for entry in list.items().iter().filter_map(Nbt::as_compound) {
            if let (Some(id), Some(level)) = (str_at(entry, "id"), int_at(entry, "lvl"))
                && level > 0
            {
                out.insert(id, Nbt::Int(level.min(255)));
            }
        }
    }
    let empty = out.iter().next().is_none();
    if !empty || hide {
        stack.set(component, levels(out, hide));
    }
    if empty {
        stack.set("minecraft:enchantment_glint_override", bool_tag(true));
    }
}

fn levels(map: NbtCompound, hide: bool) -> Nbt {
    let mut out = NbtCompound::new().with("levels", Nbt::Compound(map));
    if hide {
        out.insert("show_in_tooltip", bool_tag(false));
    }
    Nbt::Compound(out)
}

fn attributes(stack: &mut Stack, hide: bool) {
    let Some(tag) = stack.take("AttributeModifiers") else {
        return;
    };
    let entries = match &tag {
        Nbt::List(list) => list.items(),
        _ => &[],
    };
    let modifiers = entries.iter().filter_map(Nbt::as_compound).map(modifier);
    let mut out = NbtCompound::new().with("modifiers", list(modifiers.collect()));
    if hide {
        out.insert("show_in_tooltip", bool_tag(false));
    }
    stack.set("minecraft:attribute_modifiers", Nbt::Compound(out));
}

fn modifier(old: &NbtCompound) -> Nbt {
    let mut out = NbtCompound::new()
        .with("name", text_tag(""))
        .with("amount", Nbt::Double(0.0))
        .with("operation", text_tag("add_value"));
    for (from, to) in [
        ("AttributeName", "type"),
        ("Slot", "slot"),
        ("UUID", "uuid"),
        ("Name", "name"),
        ("Amount", "amount"),
    ] {
        if let Some(value) = old.get(from) {
            out.insert(to, value.clone());
        }
    }
    if let Some(operation) = int_at(old, "Operation") {
        let name = match operation {
            1 => "add_multiplied_base",
            2 => "add_multiplied_total",
            _ => "add_value",
        };
        out.insert("operation", text_tag(name));
    }
    Nbt::Compound(out)
}
