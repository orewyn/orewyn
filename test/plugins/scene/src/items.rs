//! Items as `/give` writes them: `id[component=value,!component]`.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn::nbt::Tag;
use orewyn::prelude::*;

pub(crate) fn parse(ctx: &Ctx, text: &str) -> Result<Item, Error> {
    let Some((id, components)) = text.split_once('[') else {
        return Ok(Item::new(text));
    };
    let components = components.strip_suffix(']').unwrap_or(components);
    let mut item = Item::new(id);
    for part in split(components) {
        if let Some(removed) = part.strip_prefix('!') {
            item = item.without(removed);
            continue;
        }
        let Some((name, value)) = part.split_once('=') else {
            return Err(Error::new("a component is `name=value`"));
        };
        let name = if name.contains(':') {
            String::from(name)
        } else {
            alloc::format!("minecraft:{name}")
        };
        let value = ctx.parse_snbt(value)?;
        item = match (name.as_str(), &value) {
            ("minecraft:damage", Tag::Int(damage)) => {
                item.damage(u32::try_from(*damage).unwrap_or(0))
            }
            _ => item.component(&name, value),
        };
    }
    Ok(item)
}

/// The parts between the commas that no bracket and no quotes hold.
fn split(text: &str) -> Vec<&str> {
    let (mut depth, mut quote, mut escaped, mut start) = (0_u32, None, false, 0);
    let mut parts = Vec::new();
    for (i, c) in text.char_indices() {
        match (quote, c) {
            _ if escaped => escaped = false,
            (Some(_), '\\') => escaped = true,
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '{' | '[') => depth += 1,
            (None, '}' | ']') => depth = depth.saturating_sub(1),
            (None, ',') if depth == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            (None, _) => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// Takes every item of one kind from a player, and logs `Removed <count> item(s)`.
pub(crate) fn take(ctx: &mut Ctx, player: PlayerHandle, id: &str) -> Result<(), Error> {
    let held: u32 = ctx
        .inventory(player)?
        .iter()
        .filter(|(_, item)| item.is(id))
        .map(|(_, item)| u32::from(item.amount()))
        .sum();
    ctx.take_items(player, id, held)?;
    ctx.info(alloc::format!("Removed {held} item(s)"));
    Ok(())
}
