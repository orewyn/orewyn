//! What a bundle holds and how much it weighs, as vanilla's `BundleContents` does.

use super::{ContainerFormat, ItemStack, ItemTable, MAX_COMPONENT_BYTES};
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

const CONTENTS: &str = "minecraft:bundle_contents";

/// The weight of a full bundle. An item weighs this over its stack limit.
const FULL: u32 = 64;
/// What a bundle weighs inside a bundle, beside what it holds: a sixteenth of a full one.
const NESTED: u32 = FULL / 16;
/// Deeper nesting than the weight allows, so it only stops made-up data.
const DEPTH: u8 = 16;

/// The contents of one bundle, taken out of its components.
#[derive(Debug, Clone)]
pub(crate) struct Bundle {
    /// The stacks, the one put in last first.
    pub stacks: Vec<ItemStack>,
    /// The other components of the bundle.
    own: NbtCompound,
}

/// Whether the item is a bundle of any colour.
fn is_bundle(stack: &ItemStack) -> bool {
    let name = stack.kind.name.as_str();
    name == "minecraft:bundle" || name.ends_with("_bundle")
}

fn components(stack: &ItemStack) -> Option<NbtCompound> {
    let mut bytes = &*stack.components;
    if bytes.is_empty() {
        return Some(NbtCompound::new());
    }
    NbtCompound::decode_stored(&mut bytes).ok()
}

impl Bundle {
    /// The contents of `stack`. `None` for what is no bundle, and for one with an entry that
    /// cannot be read, which stays shut so that writing it back loses nothing.
    pub(crate) fn open(
        format: &dyn ContainerFormat,
        table: &ItemTable,
        stack: &ItemStack,
    ) -> Option<Self> {
        if !is_bundle(stack) {
            return None;
        }
        let mut own = NbtCompound::new();
        let mut stacks = Vec::new();
        for (key, value) in components(stack)?.iter() {
            match value {
                Nbt::List(list) if key == CONTENTS => {
                    for entry in list.items() {
                        let bytes = encode_to_vec(entry.as_compound()?);
                        stacks.push(format.read_stack(table, &bytes)?);
                    }
                }
                _ => own.insert(key, value.clone()),
            }
        }
        Some(Self { stacks, own })
    }

    /// `bundle` with these contents. `None` if they are more than one stack can keep.
    pub(crate) fn close(&self, bundle: &ItemStack) -> Option<ItemStack> {
        let mut components = self.own.clone();
        if !self.stacks.is_empty() {
            let entries = self.stacks.iter().map(|s| Nbt::Compound(s.to_nbt()));
            let list = NbtList::new(entries.collect()).ok()?;
            components.insert(CONTENTS, Nbt::List(list));
        }
        let bytes = if components.iter().next().is_some() {
            encode_to_vec(&components)
        } else {
            Vec::new()
        };
        (bytes.len() <= MAX_COMPONENT_BYTES).then(|| ItemStack {
            components: bytes.into(),
            ..bundle.clone()
        })
    }

    /// How many of `stack` still fit; 0 for a shulker box, which no bundle takes.
    fn room(&self, format: &dyn ContainerFormat, table: &ItemTable, stack: &ItemStack) -> u8 {
        if stack.kind.name.ends_with("shulker_box") {
            return 0;
        }
        let held = total(format, table, &self.stacks, DEPTH);
        let one = weight(format, table, stack, DEPTH);
        u8::try_from(FULL.saturating_sub(held) / one).unwrap_or(u8::MAX)
    }

    /// Moves what fits of `from` to the front, and joins it to a stack of its kind. Returns
    /// how many went.
    pub(crate) fn insert(
        &mut self,
        format: &dyn ContainerFormat,
        table: &ItemTable,
        from: &mut Option<ItemStack>,
    ) -> u8 {
        let Some(stack) = from.as_ref() else {
            return 0;
        };
        let moved = self.room(format, table, stack).min(stack.count);
        let Some(mut inside) = stack.with_count(moved) else {
            return 0;
        };
        *from = stack.with_count(stack.count - moved);
        let joins = |s: &ItemStack| s.kind.max_stack > 1 && s.same_as(&inside);
        if let Some(at) = self.stacks.iter().position(joins) {
            let there = self.stacks.remove(at);
            inside.count = inside.count.saturating_add(there.count);
        }
        self.stacks.insert(0, inside);
        moved
    }

    /// Takes out the stack at `picked`, or the first one without a pick.
    pub(crate) fn take(&mut self, picked: Option<usize>) -> Option<ItemStack> {
        let at = picked.filter(|&i| i < self.stacks.len()).unwrap_or(0);
        (at < self.stacks.len()).then(|| self.stacks.remove(at))
    }
}

/// What one item weighs in a bundle.
///
/// `ponytail:` whole sixty-fourths, exact for the limits of vanilla's items (1, 16 and 64);
/// another limit rounds up. Upgrade path: fractions.
fn weight(format: &dyn ContainerFormat, table: &ItemTable, stack: &ItemStack, depth: u8) -> u32 {
    if is_bundle(stack) {
        let inside = Bundle::open(format, table, stack).filter(|_| depth > 0);
        return inside.map_or(FULL, |b| {
            NESTED + total(format, table, &b.stacks, depth - 1)
        });
    }
    let bees = components(stack).is_some_and(
        |c| matches!(c.get("minecraft:bees"), Some(Nbt::List(l)) if !l.items().is_empty()),
    );
    if bees {
        return FULL;
    }
    FULL.div_ceil(u32::from(stack.kind.max_stack.max(1)))
}

fn total(format: &dyn ContainerFormat, table: &ItemTable, stacks: &[ItemStack], depth: u8) -> u32 {
    let each = stacks.iter();
    each.map(|s| weight(format, table, s, depth).saturating_mul(u32::from(s.count)))
        .fold(0, u32::saturating_add)
}
