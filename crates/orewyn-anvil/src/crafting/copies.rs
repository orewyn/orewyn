//! Copying books and banners, repairing, tipped arrows and decorated pots.

use crate::model::item::{ItemStack, Made};
use crate::wire::{Nbt, NbtCompound};

use super::stack::{components, entries, number, with};
use super::{Placed, Special};

const PATTERNS: &str = "minecraft:banner_patterns";
const BOOK: &str = "minecraft:written_book_content";
const ENCHANTMENTS: &str = "minecraft:enchantments";
const POTION: &str = "minecraft:potion_contents";
/// The enchantments that vanilla's `#curse` tag holds, which a repair keeps.
pub(super) const CURSES: [&str; 2] = ["minecraft:binding_curse", "minecraft:vanishing_curse"];
/// The places of a pot's back, left, right and front on a grid of 3.
const SIDES: [usize; 4] = [1, 3, 5, 7];

pub(super) fn imbue(recipe: &Special, grid: &[Option<&ItemStack>], width: usize) -> Option<Made> {
    let Special::Imbue {
        source,
        material,
        result,
        count,
    } = recipe
    else {
        return None;
    };
    if width != 3 || grid.len() != 9 {
        return None;
    }
    let fits = grid.iter().enumerate().all(|(i, s)| {
        let wanted = if i == 4 { source } else { material };
        s.is_some_and(|s| wanted.contains(&s.kind.id))
    });
    let potion = components(grid.get(4).copied().flatten().filter(|_| fits)?);
    let mut kept = NbtCompound::new();
    if let Some(contents) = potion.get(POTION) {
        kept.insert(POTION, contents.clone());
    }
    with(result, *count, 0, &kept).map(Made::from)
}

pub(super) fn pot(recipe: &Special, grid: &[Option<&ItemStack>], width: usize) -> Option<Made> {
    let Special::Pot { sides, result } = recipe else {
        return None;
    };
    if width != 3 || grid.iter().filter(|s| s.is_some()).count() != 4 {
        return None;
    }
    let mut decorations = NbtCompound::new();
    let keys = ["back", "left", "right", "front"];
    for ((place, wanted), key) in SIDES.iter().zip(sides).zip(keys) {
        let stack = grid.get(*place).copied().flatten()?;
        if !wanted.contains(&stack.kind.id) {
            return None;
        }
        let id = Nbt::String(stack.kind.name.clone());
        decorations.insert(key, Nbt::Compound(NbtCompound::new().with("id", id)));
    }
    let mut kept = NbtCompound::new();
    kept.insert("minecraft:pot_decorations", Nbt::Compound(decorations));
    with(result, 1, 0, &kept).map(Made::from)
}

fn curses(stack: &ItemStack) -> Vec<(&'static str, i32)> {
    let kept = components(stack);
    let all = kept.get(ENCHANTMENTS).and_then(Nbt::as_compound);
    CURSES
        .into_iter()
        .filter_map(|c| Some((c, number(all?.get(c))?)))
        .collect()
}

pub(super) fn repair(items: &Placed<'_>) -> Option<Made> {
    let &[(_, first), (_, second)] = items.as_slice() else {
        return None;
    };
    let max = first.kind.max_damage;
    if first.kind.id != second.kind.id || first.count != 1 || second.count != 1 || max == 0 {
        return None;
    }
    let left = |s: &ItemStack| max.saturating_sub(s.damage);
    let durability = left(first) + left(second) + max * 5 / 100;
    let mut enchantments = NbtCompound::new();
    let (a, b) = (curses(first), curses(second));
    for name in CURSES {
        let level = a
            .iter()
            .chain(&b)
            .filter(|c| c.0 == name)
            .map(|c| c.1)
            .max();
        if let Some(level) = level {
            enchantments.insert(name, Nbt::Int(level));
        }
    }
    let mut kept = NbtCompound::new();
    if !enchantments.is_empty() {
        kept.insert(ENCHANTMENTS, Nbt::Compound(enchantments));
    }
    with(&first.kind, 1, max.saturating_sub(durability), &kept).map(Made::from)
}

pub(super) fn banner(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::BannerCopy { banner, result } = recipe else {
        return None;
    };
    let &[(i, a), (j, b)] = items.as_slice() else {
        return None;
    };
    // Banners of one colour are one item.
    if a.kind.id != b.kind.id || !banner.contains(&a.kind.id) {
        return None;
    }
    let layers = |s: &ItemStack| entries(&components(s), PATTERNS).len();
    let (place, source) = match (layers(a), layers(b)) {
        (1..=6, 0) => (i, a),
        (0, 1..=6) => (j, b),
        _ => return None,
    };
    let stack = with(result, 1, source.damage, &components(source))?;
    Some(Made {
        stack,
        keep: vec![place],
        left: None,
    })
}

pub(super) fn book(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::BookCopy {
        source,
        material,
        generations,
        result,
    } = recipe
    else {
        return None;
    };
    let mut written = None;
    let mut blanks: u8 = 0;
    for &(i, stack) in items {
        if source.contains(&stack.kind.id) {
            if written.replace((i, stack)).is_some() {
                return None;
            }
        } else if material.contains(&stack.kind.id) {
            blanks = blanks.saturating_add(1);
        } else {
            return None;
        }
    }
    let (place, book) = written.filter(|_| blanks > 0)?;
    let mut kept = components(book);
    let mut content = kept.get(BOOK).and_then(Nbt::as_compound)?.clone();
    let generation = number(content.get("generation")).unwrap_or(0);
    if !generations.contains(&generation) {
        return None;
    }
    content.insert("generation", Nbt::Int(generation + 1));
    kept.insert(BOOK, Nbt::Compound(content));
    let stack = with(result, blanks, 0, &kept)?;
    Some(Made {
        stack,
        keep: vec![place],
        left: None,
    })
}
