//! The mouse buttons, the number keys and the double click.

use crate::model::item::ItemStack;

use super::{Board, Rule, split};

/// The swap button of the off hand key.
const OFF_HAND_KEY: i8 = 40;

impl Board<'_> {
    /// A click outside the screen with items on the cursor, which throws them.
    pub(super) fn drop_cursor(&mut self, button: i8) {
        let count = if button == 0 { u8::MAX } else { 1 };
        if let Some(stack) = split(&mut self.cursor, count) {
            self.thrown.push(stack);
        }
    }

    /// The drop key over a slot: one item, or the stack with the control key. A result is
    /// made whole and thrown; with the control key, as long as the station makes the item.
    pub(super) fn throw(&mut self, at: usize, button: i8) {
        if self.cursor.is_some() {
            return;
        }
        let Some(slot) = self.slots.get_mut(at) else {
            return;
        };
        if slot.rule == Rule::Result {
            return self.throw_result(button != 0);
        }
        let count = if button == 0 { 1 } else { u8::MAX };
        self.thrown.extend(split(&mut slot.stack, count));
    }

    fn throw_result(&mut self, all: bool) {
        let Some(first) = self.result() else { return };
        // A grid holds at most 99 of each item.
        for _ in 0..99 {
            let next = self.result().filter(|m| m.kind.id == first.kind.id);
            let Some(made) = next.and_then(|m| self.hand_out(m)) else {
                return;
            };
            self.consume();
            self.refresh();
            self.thrown.push(made);
            if !all {
                return;
            }
        }
    }

    pub(super) fn pickup(&mut self, at: usize, button: i8) {
        let Some(slot) = self.slots.get(at) else {
            return;
        };
        if slot.rule == Rule::Result {
            return self.take_result();
        }
        if self.bundle_click(at, button) {
            return;
        }
        let Some(slot) = self.slots.get(at) else {
            return;
        };
        let left = button == 0;
        match (slot.stack.clone(), self.cursor.take()) {
            (Some(there), None) => {
                let count = if left {
                    there.count
                } else {
                    there.count.div_ceil(2)
                };
                if let Some(slot) = self.slots.get_mut(at) {
                    self.cursor = split(&mut slot.stack, count);
                }
            }
            (there, Some(held)) => {
                let mut held = Some(held);
                let fits = there
                    .as_ref()
                    .is_none_or(|t| held.as_ref().is_some_and(|h| h.same_as(t)));
                if slot.rule == Rule::Output {
                    self.cursor = held;
                    self.take_output(at);
                } else if fits {
                    self.put(&mut held, at, if left { u8::MAX } else { 1 });
                    self.cursor = held;
                } else {
                    self.exchange(at, held);
                }
            }
            (None, None) => {}
        }
    }

    /// Puts the cursor in the slot and takes what was there.
    fn exchange(&mut self, at: usize, held: Option<ItemStack>) {
        let Some(slot) = self.slots.get_mut(at) else {
            self.cursor = held;
            return;
        };
        match &held {
            Some(h) if slot.limit(h, self.recipes) >= h.count => {
                self.cursor = slot.stack.take();
                slot.stack = held;
            }
            _ => self.cursor = held,
        }
    }

    /// Adds a furnace output to a cursor that holds the same item.
    fn take_output(&mut self, at: usize) {
        let (Some(slot), Some(held)) = (self.slots.get_mut(at), &self.cursor) else {
            return;
        };
        let Some(there) = &slot.stack else { return };
        let room = held.kind.max_stack - held.count.min(held.kind.max_stack);
        if there.same_as(held) && there.count <= room {
            self.cursor = held.with_count(held.count + there.count);
            slot.stack = None;
        }
    }

    pub(super) fn swap(&mut self, at: usize, button: i8) {
        let other = if button == OFF_HAND_KEY {
            self.off_hand
        } else {
            let Some(slot) = usize::try_from(button)
                .ok()
                .and_then(|b| self.hotbar.get(b))
            else {
                return;
            };
            *slot
        };
        if other == at || other >= self.slots.len() || at >= self.slots.len() {
            return;
        }
        let there = self.slots.get(at).and_then(|s| s.stack.clone());
        let held = self.slots.get(other).and_then(|s| s.stack.clone());
        let rule = self.slots.get(at).map(|s| s.rule.clone());
        if rule == Some(Rule::Result) {
            if held.is_none()
                && self.may_take()
                && let Some(made) = there.and_then(|s| self.hand_out(s))
            {
                self.consume();
                self.set(other, Some(made));
            }
            return;
        }
        let fits = |i: usize, s: &Option<ItemStack>| {
            s.as_ref().is_none_or(|s| {
                self.slots
                    .get(i)
                    .is_some_and(|t| t.limit(s, self.recipes) >= s.count)
            })
        };
        // Taking from an output is always allowed, putting into it never.
        if fits(other, &there) && fits(at, &held) {
            self.set(at, held);
            self.set(other, there);
        }
    }

    pub(super) fn set(&mut self, at: usize, stack: Option<ItemStack>) {
        if let Some(slot) = self.slots.get_mut(at) {
            slot.stack = stack;
        }
    }

    pub(super) fn clone_stack(&mut self, at: usize) {
        let marked =
            self.chart().is_some() && self.slots.get(at).is_some_and(|s| s.rule == Rule::Result);
        // A marked output is no item of its own: it has to be taken.
        if !self.creative || self.cursor.is_some() || marked {
            return;
        }
        let there = self.slots.get(at).and_then(|s| s.stack.as_ref());
        self.cursor = there.and_then(|s| s.with_count(s.kind.max_stack));
    }

    /// A double click: the cursor collects the same items, part stacks first.
    pub(super) fn gather(&mut self, clicked: usize) {
        let Some(mut held) = self.cursor.take() else {
            return;
        };
        let max = held.kind.max_stack;
        let occupied = self.slots.get(clicked).is_some_and(|s| s.stack.is_some());
        for full in [false, true] {
            for i in 0..self.slots.len() {
                let Some(slot) = self.slots.get_mut(i) else {
                    continue;
                };
                let takes = !occupied
                    && slot.rule != Rule::Result
                    && slot
                        .stack
                        .as_ref()
                        .is_some_and(|s| s.same_as(&held) && (full || s.count < max));
                if takes
                    && held.count < max
                    && let Some(got) = split(&mut slot.stack, max - held.count)
                {
                    held.count += got.count;
                }
            }
        }
        self.cursor = Some(held);
    }
}
