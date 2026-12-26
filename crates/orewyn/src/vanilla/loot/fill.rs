//! Where the stacks of a roll go in a container.

use crate::vanilla::loot::item::ItemStack;
use crate::vanilla::loot::random::{LootRandom, between, shuffle};

/// Spreads `stacks` over the empty slots of a container as vanilla does, and
/// returns each stack with its slot. Larger stacks are split while slots remain.
/// Stacks beyond the last free slot are dropped, as vanilla drops them.
///
/// `random` must be the source that rolled the stacks, so the draws continue.
pub fn fill(
    mut stacks: Vec<ItemStack>,
    mut free_slots: Vec<usize>,
    random: &mut dyn LootRandom,
) -> Vec<(usize, ItemStack)> {
    shuffle(random, &mut free_slots);
    split(&mut stacks, free_slots.len(), random);
    let slots = free_slots.into_iter().rev();
    slots.zip(stacks).collect()
}

/// Shuffles the stacks and splits them over the free slots.
fn split(stacks: &mut Vec<ItemStack>, slots: usize, random: &mut dyn LootRandom) {
    stacks.retain(|s| !s.is_empty());
    let (mut large, small): (Vec<_>, Vec<_>) = std::mem::take(stacks)
        .into_iter()
        .partition(|s| s.count > 1);
    *stacks = small;
    while slots > stacks.len() + large.len() && !large.is_empty() {
        let last = i32::try_from(large.len() - 1).unwrap_or(i32::MAX);
        let at = usize::try_from(between(random, 0, last)).unwrap_or_default();
        let mut stack = large.remove(at.min(large.len() - 1));
        let amount = between(random, 1, stack.count / 2);
        let mut half = stack.clone();
        half.count = amount;
        stack.count -= amount;
        for part in [stack, half] {
            if part.count > 1 && random.boolean() {
                large.push(part);
            } else {
                stacks.push(part);
            }
        }
    }
    stacks.append(&mut large);
    shuffle(random, stacks);
}
