//! The slots that `/item` names, as the host contracts number them (`host:inventory`). The
//! numbers cross as the slot byte of an [item stack entry](super::item_stacks).

use crate::world::prelude::{String, ToString};

/// Numbered slots that share a name, such as `enderchest.0` to `enderchest.26`.
struct Range {
    prefix: &'static str,
    first: u8,
    count: u8,
}

macro_rules! ranges {
    ($($name:ident $prefix:literal $first:literal $count:literal;)*) => {
        $(const $name: Range = Range { prefix: $prefix, first: $first, count: $count };)*
        /// The names that [`name`] answers with, first to last.
        const NAMED: &[Range] = &[$($name),*];
    };
}

ranges! {
    CONTAINER "container." 0 54;
    ENDER "enderchest." 200 27;
    VILLAGER "villager." 120 8;
    HORSE "horse." 130 15;
    CRAFTING "player.crafting." 111 4;
}

/// The main hand.
pub const MAIN_HAND: u8 = 98;
/// The off hand.
pub const OFF_HAND: u8 = 99;
/// The boots.
pub const FEET: u8 = 100;
/// The leggings.
pub const LEGS: u8 = 101;
/// The chestplate or elytra.
pub const CHEST: u8 = 102;
/// The helmet.
pub const HEAD: u8 = 103;
/// The armor of an animal.
pub const BODY: u8 = 105;
/// The saddle of an animal.
pub const SADDLE: u8 = 106;
/// The chest that a donkey, mule or llama carries.
pub const HORSE_CHEST: u8 = 107;
/// The stack on the cursor of a player.
pub const CURSOR: u8 = 110;
/// The first of the 54 `container.` slots.
pub const CONTAINER_0: u8 = CONTAINER.first;
/// The first of the 27 slots of an ender chest.
pub const ENDER_0: u8 = ENDER.first;
/// The first of the 8 slots of a mob that carries an inventory.
pub const VILLAGER_0: u8 = VILLAGER.first;
/// The first of the 15 slots of the chest of a mount.
pub const HORSE_0: u8 = HORSE.first;
/// The first of the 4 slots of the crafting grid of a player.
pub const CRAFTING_0: u8 = CRAFTING.first;

const SINGLE: [(&str, u8); 11] = [
    ("weapon.mainhand", MAIN_HAND),
    ("weapon.offhand", OFF_HAND),
    ("armor.feet", FEET),
    ("armor.legs", LEGS),
    ("armor.chest", CHEST),
    ("armor.head", HEAD),
    ("armor.body", BODY),
    ("saddle", SADDLE),
    ("horse.chest", HORSE_CHEST),
    ("player.cursor", CURSOR),
    // An alias: `name` answers `weapon.mainhand`.
    ("weapon", MAIN_HAND),
];

/// Names that `/item` gives to `container.` slots: the prefix, the first such slot and how many.
const ALIASES: [(&str, u8, u8); 2] = [("hotbar.", 0, 9), ("inventory.", 9, 27)];

/// The number after `prefix`, if it is below `count`. Only as `/item` writes it.
fn index(name: &str, prefix: &str, count: u8) -> Option<u8> {
    let digits = name.strip_prefix(prefix)?;
    let n: u8 = digits.parse().ok()?;
    (n < count && n.to_string() == digits).then_some(n)
}

/// The number of the slot that `/item` calls `slot`, such as `armor.head` or `hotbar.3`.
#[must_use]
pub fn number(slot: &str) -> Option<u8> {
    let single = SINGLE.iter().find(|(name, _)| *name == slot).map(|s| s.1);
    let ranged = || {
        let mut all = NAMED.iter();
        all.find_map(|r| Some(r.first + index(slot, r.prefix, r.count)?))
    };
    let alias = || {
        let mut all = ALIASES.iter();
        all.find_map(|&(prefix, first, count)| Some(first + index(slot, prefix, count)?))
    };
    // `contents` is what an item frame or a loose item holds.
    let contents = || (slot == "contents").then_some(CONTAINER.first);
    single.or_else(ranged).or_else(alias).or_else(contents)
}

/// The name of a slot number. A slot with other names too is answered as `container.`.
#[must_use]
pub fn name(number: u8) -> Option<String> {
    if let Some((name, _)) = SINGLE.iter().find(|(_, n)| *n == number) {
        return Some((*name).to_string());
    }
    let range = NAMED
        .iter()
        .find(|r| (r.first..r.first + r.count).contains(&number))?;
    let mut name = range.prefix.to_string();
    name.push_str(&(number - range.first).to_string());
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_with_a_name_reads_back() {
        let named = (0..=u8::MAX).filter_map(|n| Some((n, name(n)?)));
        assert_eq!(named.clone().count(), 54 + 27 + 8 + 15 + 4 + 10);
        for (n, name) in named {
            assert_eq!(number(&name), Some(n), "{name}");
        }
    }

    #[test]
    fn the_other_names_of_a_slot_mean_it() {
        assert_eq!(number("hotbar.2"), number("container.2"));
        assert_eq!(number("inventory.0"), number("container.9"));
        assert_eq!(number("contents"), number("container.0"));
        assert_eq!(number("weapon"), Some(MAIN_HAND));
        for none in ["hotbar.9", "container.54", "container.01", "armor", ""] {
            assert_eq!(number(none), None, "{none}");
        }
    }
}
