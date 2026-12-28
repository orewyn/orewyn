//! What two inputs of an anvil make and what it costs, as in vanilla.

use orewyn_shared::world::anvil::AnvilBook;

use crate::model::item::{AnvilFacts, AnvilFormat, Forged, ItemStack, Reforge, Rename};

/// The most levels that an anvil asks of a survival player.
const TOO_EXPENSIVE: u64 = 40;
const BOOK: &str = "minecraft:enchanted_book";

/// What an anvil is asked about.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    /// The first input.
    pub input: &'a ItemStack,
    /// The second input.
    pub addition: Option<&'a ItemStack>,
    /// What the player typed; blank takes a custom name away.
    pub name: &'a str,
    /// Whether the player is in creative mode.
    pub creative: bool,
}

/// What the second input does to the first.
#[derive(Default)]
struct Work {
    damage: u32,
    cost: u64,
    materials: u8,
    enchantments: Vec<(String, i32)>,
}

/// What the anvil makes of the inputs, and what it costs.
pub fn forge(format: &dyn AnvilFormat, book: Option<&dyn AnvilBook>, on: Inputs<'_>) -> Forged {
    let facts = format.anvil_facts(on.input);
    let mut prior = u64::from(facts.repair_cost);
    let mut work = Work {
        damage: on.input.damage,
        enchantments: facts.enchantments.clone(),
        ..Work::default()
    };
    let mut added_cost = 0;
    if let Some(addition) = on.addition {
        let added = format.anvil_facts(addition);
        added_cost = added.repair_cost;
        prior += u64::from(added_cost);
        if apply(&mut work, &facts, &added, addition, book, on).is_none() {
            return Forged::default();
        }
    }
    let name = rename(&facts, on.name);
    let renaming = u64::from(name != Rename::Keep);
    work.cost += renaming;
    if work.cost == 0 {
        return Forged::default();
    }
    let only_rename = renaming == work.cost;
    let mut price = (prior + work.cost).min(u64::from(i32::MAX.unsigned_abs()));
    if only_rename {
        price = price.min(TOO_EXPENSIVE - 1);
    }
    let mut repair_cost = facts.repair_cost.max(added_cost);
    if !only_rename {
        repair_cost = repair_cost.saturating_mul(2).saturating_add(1);
    }
    let change = Reforge {
        damage: work.damage,
        repair_cost,
        enchantments: work.enchantments,
        name,
    };
    let affordable = price < TOO_EXPENSIVE || on.creative;
    Forged {
        result: affordable
            .then(|| format.reforged(on.input, &change))
            .flatten(),
        cost: u32::try_from(price).unwrap_or(u32::MAX),
        materials: work.materials,
        only_rename,
    }
}

/// The change of the custom name that the typed text asks for.
fn rename(facts: &AnvilFacts, typed: &str) -> Rename {
    if typed.trim().is_empty() {
        return facts.name.as_ref().map_or(Rename::Keep, |_| Rename::Clear);
    }
    if facts.name.as_deref() == Some(typed) {
        Rename::Keep
    } else {
        Rename::Set(typed.to_owned())
    }
}

/// Puts the second input on the first; `None` if the two make nothing.
fn apply(
    work: &mut Work,
    facts: &AnvilFacts,
    added: &AnvilFacts,
    addition: &ItemStack,
    book: Option<&dyn AnvilBook>,
    on: Inputs<'_>,
) -> Option<()> {
    let kind = &on.input.kind;
    let damageable = kind.max_damage > 0 && !facts.unbreakable;
    if damageable && kind.repairable.iter().any(|r| *r == addition.kind.name) {
        return mend(work, kind.max_damage, addition.count);
    }
    let stored = addition.kind.name == BOOK;
    if !stored && (kind.id != addition.kind.id || !damageable) {
        return None;
    }
    if damageable && !stored {
        join(work, kind.max_damage, on.input, addition);
    }
    enchant(work, added, book, on, stored)
}

/// Repairs with material: a quarter of the durability for each item.
fn mend(work: &mut Work, max: u32, count: u8) -> Option<()> {
    let mut step = work.damage.min(max / 4);
    if step == 0 {
        return None;
    }
    while step > 0 && work.materials < count {
        work.damage -= step;
        work.cost += 1;
        work.materials += 1;
        step = work.damage.min(max / 4);
    }
    Some(())
}

/// Repairs with another of the same item: what both have left, and 12 % more.
fn join(work: &mut Work, max: u32, input: &ItemStack, addition: &ItemStack) {
    let left = u64::from(max.saturating_sub(input.damage))
        + u64::from(addition.kind.max_damage.saturating_sub(addition.damage))
        + u64::from(max) * 12 / 100;
    let damage = u32::try_from(u64::from(max).saturating_sub(left)).unwrap_or(0);
    if damage < work.damage {
        work.damage = damage;
        work.cost += 2;
    }
}

/// Adds the enchantments of the second input; `None` if it has some and none fits.
fn enchant(
    work: &mut Work,
    added: &AnvilFacts,
    book: Option<&dyn AnvilBook>,
    on: Inputs<'_>,
    stored: bool,
) -> Option<()> {
    let Some(book) = book else {
        return Some(());
    };
    let (mut fitted, mut refused) = (false, false);
    for (id, level) in &added.enchantments {
        let Some(rule) = book.anvil_enchantment(&on.input.kind.name, id) else {
            continue;
        };
        let have = work.enchantments.iter().find(|e| e.0 == *id).map(|e| e.1);
        let level = match have {
            Some(have) if have == *level => level.saturating_add(1),
            have => have.unwrap_or(0).max(*level),
        };
        let mut fits = rule.supports || on.creative || on.input.kind.name == BOOK;
        for (other, _) in &work.enchantments {
            if other != id && !book.compatible(id, other) {
                fits = false;
                work.cost += 1;
            }
        }
        if !fits {
            refused = true;
            continue;
        }
        fitted = true;
        let level = level.min(rule.max_level);
        match work.enchantments.iter_mut().find(|e| e.0 == *id) {
            Some(e) => e.1 = level,
            None => work.enchantments.push((id.clone(), level)),
        }
        let each = if stored {
            (rule.cost / 2).max(1)
        } else {
            rule.cost
        };
        work.cost += u64::try_from(each.saturating_mul(level)).unwrap_or(0);
        // A stack is not enchanted as one.
        if on.input.count > 1 {
            work.cost = TOO_EXPENSIVE;
        }
    }
    (fitted || !refused).then_some(())
}
