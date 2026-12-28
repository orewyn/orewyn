//! The clicks that fill and empty a bundle, on the cursor or in a slot, as vanilla's
//! `BundleItem` takes them.

use crate::model::item::{Bundle, ContainerFormat, ItemStack};

use super::{Board, Rule, split};

/// What a board needs for its bundles.
pub(crate) struct Bundles<'a> {
    pub format: &'a dyn ContainerFormat,
    /// The bundle that the player scrolled in, as it was then, and the stack it picked.
    pub picked: Option<(ItemStack, usize)>,
}

impl Board<'_> {
    fn open_bundle(&self, stack: &ItemStack) -> Option<Bundle> {
        Bundle::open(self.bundles.as_ref()?.format, self.items, stack)
    }

    fn picked_in(&self, bundle: &ItemStack) -> Option<usize> {
        let (stack, at) = self.bundles.as_ref()?.picked.as_ref()?;
        (stack == bundle).then_some(*at)
    }

    /// Whether the bundle rules took the click on slot `at`.
    pub(super) fn bundle_click(&mut self, at: usize, button: i8) -> bool {
        let left = button == 0;
        self.click_with_bundle(at, left) || self.click_on_bundle(at, left)
    }

    /// The bundle is on the cursor: a left click takes a slot's stack into it, a right click
    /// on an empty slot puts one stack out.
    fn click_with_bundle(&mut self, at: usize, left: bool) -> bool {
        let Some((cursor, mut bundle)) = self
            .cursor
            .clone()
            .and_then(|c| self.open_bundle(&c).map(|b| (c, b)))
        else {
            return false;
        };
        let Some(slot) = self.slots.get(at) else {
            return false;
        };
        let (there, rule) = (slot.stack.clone(), slot.rule.clone());
        if left != there.is_some() {
            return false;
        }
        let mut slot_stack = there;
        if left {
            // `ponytail:` an output gives nothing to a bundle, as taking from one crafts or
            // pays. Upgrade path: take it as `take_output` does.
            if rule != Rule::Output {
                let Some(format) = self.bundles.as_ref().map(|b| b.format) else {
                    return false;
                };
                bundle.insert(format, self.items, &mut slot_stack);
                if let Some(written) = bundle.close(&cursor) {
                    self.cursor = Some(written);
                    self.set(at, slot_stack);
                }
            }
            return true;
        }
        let mut out = bundle.take(self.picked_in(&cursor));
        let count = out.as_ref().map_or(0, |s| s.count);
        let fits = self.fits(at, out.as_ref()).min(count);
        let into = split(&mut out, fits);
        if let Some(back) = out {
            bundle.stacks.insert(0, back);
        }
        if let Some(written) = bundle.close(&cursor) {
            self.cursor = Some(written);
            self.set(at, into);
        }
        true
    }

    /// The bundle is in the slot: a left click puts the cursor's stack into it, a right click
    /// takes one stack out to the empty cursor.
    fn click_on_bundle(&mut self, at: usize, left: bool) -> bool {
        let Some(slot) = self.slots.get(at) else {
            return false;
        };
        let Some(there) = slot.stack.clone() else {
            return false;
        };
        // What the slot could not take, it does not let be changed.
        let shut = slot.limit(&there, self.recipes) == 0;
        // A left click with a stack changes it, and so does a right click without one.
        if shut || left != self.cursor.is_some() {
            return false;
        }
        let Some(mut bundle) = self.open_bundle(&there) else {
            return false;
        };
        let mut cursor = self.cursor.clone();
        if left {
            let Some(format) = self.bundles.as_ref().map(|b| b.format) else {
                return false;
            };
            bundle.insert(format, self.items, &mut cursor);
        } else {
            cursor = bundle.take(self.picked_in(&there));
        }
        if let Some(written) = bundle.close(&there) {
            self.cursor = cursor;
            self.set(at, Some(written));
        }
        true
    }

    /// How many of `stack` the empty slot `at` takes.
    fn fits(&self, at: usize, stack: Option<&ItemStack>) -> u8 {
        let slot = self.slots.get(at);
        let limit = slot.zip(stack).map(|(slot, s)| slot.limit(s, self.recipes));
        limit.unwrap_or(0)
    }
}
