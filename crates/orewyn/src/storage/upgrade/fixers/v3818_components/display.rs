//! `display`, `BlockStateTag`, `CanDestroy` and `CanPlaceOn`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::text::translatable_json;
use crate::storage::upgrade::block_entities::util::{
    bool_tag, compound, list, list_at, number, str_at, text_tag,
};

use super::Stack;

/// The block state properties that are booleans, which `BlockStateTag` may hold as
/// numbers.
const BOOLEAN_PROPERTIES: &str = "attached bottom conditional disarmed drag enabled extended eye \
    falling hanging has_bottle_0 has_bottle_1 has_bottle_2 has_record has_book inverted in_wall lit \
    locked occupied open persistent powered short signal_fire snowy triggered unstable waterlogged \
    berries bloom shrieking can_summon up down north east south west slot_0_occupied \
    slot_1_occupied slot_2_occupied slot_3_occupied slot_4_occupied slot_5_occupied cracked \
    crafting";

pub(super) fn block_state(state: Nbt) -> Nbt {
    let Nbt::Compound(state) = state else {
        return state;
    };
    let mut out = NbtCompound::new();
    for (name, value) in state.iter() {
        let is_bool = BOOLEAN_PROPERTIES.split_whitespace().any(|p| p == name);
        let value = match number(value) {
            Some(v) if is_bool => text_tag((v != 0).to_string()),
            Some(v) => text_tag(v.to_string()),
            None => value.clone(),
        };
        out.insert(name, value);
    }
    Nbt::Compound(out)
}

pub(super) fn display(stack: &mut Stack, hide_color: bool) {
    stack.sub_tag("display", |stack, display| {
        if let Some(name @ Nbt::String(_)) = display.get("Name") {
            stack.set("minecraft:custom_name", name.clone());
        }
        if display.get("Lore").is_some() {
            let lines = list_at(display, "Lore").unwrap_or_default().iter();
            let lines = lines.filter(|l| l.as_str().is_some()).cloned().collect();
            stack.set("minecraft:lore", list(lines));
        }
        dyed_color(stack, display, hide_color);
        if let Some(key) = str_at(display, "LocName") {
            stack.set("minecraft:item_name", text_tag(translatable_json(key)));
        }
        if stack.is(&["minecraft:filled_map"])
            && let Some(color) = display.get("MapColor")
        {
            stack.set("minecraft:map_color", color.clone());
        }
        for key in ["Name", "Lore", "color", "LocName", "MapColor"] {
            display.remove(key);
        }
    });
}

fn dyed_color(stack: &mut Stack, display: &NbtCompound, hide: bool) {
    let color = display.get("color").and_then(number);
    if color.is_none() && !hide {
        return;
    }
    let rgb = color
        .and_then(|c| i32::try_from(c).ok())
        .unwrap_or(0xA0_6540);
    let mut dyed = NbtCompound::new().with("rgb", Nbt::Int(rgb));
    if hide {
        dyed.insert("show_in_tooltip", bool_tag(false));
    }
    stack.set("minecraft:dyed_color", Nbt::Compound(dyed));
}

pub(super) fn adventure(stack: &mut Stack, key: &str, component: &str, hide: bool) {
    let Some(tag) = stack.take(key) else { return };
    let blocks = match &tag {
        Nbt::List(list) => list.items(),
        _ => &[],
    };
    let predicates = blocks
        .iter()
        .map(|b| b.as_str().map_or_else(|| b.clone(), predicate))
        .collect();
    let mut out = NbtCompound::new().with("predicates", list(predicates));
    if hide {
        out.insert("show_in_tooltip", bool_tag(false));
    }
    stack.set(component, Nbt::Compound(out));
}

/// `name[a=b,c=d]{nbt}` as a block predicate.
fn predicate(text: &str) -> Nbt {
    let states = text.find('[');
    let nbt = text.find('{');
    let end = states.into_iter().chain(nbt).min().unwrap_or(text.len());
    let mut out = NbtCompound::new().with("blocks", text_tag(text[..end].trim()));
    if let Some(start) = states
        && let Some(len) = text[start + 1..].find(']')
    {
        let entries = text[start + 1..start + 1 + len]
            .split(',')
            .filter_map(|entry| {
                let (name, value) = entry.split_once('=')?;
                Some((name.trim(), text_tag(value.trim())))
            });
        out.insert("state", compound(entries));
    }
    if let Some(start) = nbt
        && let Some(len) = text[start + 1..].find('}')
    {
        out.insert("nbt", text_tag(&text[start..=start + 1 + len]));
    }
    Nbt::Compound(out)
}
