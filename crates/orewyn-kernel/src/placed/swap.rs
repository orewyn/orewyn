//! Which slot of an armour stand a use is about, and whether the stand lets it change, as
//! vanilla's `ArmorStand.interact`.

use orewyn_shared::world::Stand;

/// The slots of [`Stand::equipment`].
pub(super) const MAIN_HAND: usize = 0;
const OFF_HAND: usize = 1;
const FEET: usize = 2;
const LEGS: usize = 3;
const CHEST: usize = 4;
const HEAD: usize = 5;

/// Vanilla's bit of each slot in `DisabledSlots`, which shuts it. Eight bits up only shuts
/// taking from it, and sixteen only putting into it.
const BIT: [u32; 6] = [0, 5, 1, 2, 3, 4];
const TAKING: u32 = 8;
const PUTTING: u32 = 16;

/// What a stand keeps shut, and whether it has arms.
#[derive(Clone, Copy)]
pub(super) struct Locks {
    pub disabled: u32,
    pub arms: bool,
}

impl Locks {
    fn has(self, slot: usize, offset: u32) -> bool {
        BIT.get(slot)
            .is_some_and(|bit| self.disabled & (1 << (bit + offset)) != 0)
    }

    /// Whether the slot is shut altogether: a hand is on a stand without arms.
    fn shut(self, slot: usize) -> bool {
        self.has(slot, 0) || (slot <= OFF_HAND && !self.arms)
    }

    /// Whether a hand may swap what `slot` holds, `worn`, for `held` items.
    pub(super) fn swaps(self, slot: usize, worn: bool, held: u32) -> bool {
        let direction = if worn { TAKING } else { PUTTING };
        // A stack of several only goes into an empty slot.
        !(self.has(slot, direction) || worn && held > 1) && (worn || held > 0)
    }
}

/// The slot that a use changes. `item` is where the held item is worn, and `None` for an
/// empty hand, which takes what the click `height` above the feet points at.
pub(super) fn slot_of(
    stand: &Stand,
    locks: Locks,
    item: Option<usize>,
    height: f32,
) -> Option<usize> {
    let filled = |slot: usize| stand.equipment.get(slot).is_some_and(|s| !s.is_empty());
    let Some(item) = item else {
        let clicked = clicked(stand.flags & Stand::SMALL != 0, height, filled);
        let slot = if locks.shut(clicked) {
            MAIN_HAND
        } else {
            clicked
        };
        return filled(slot).then_some(slot);
    };
    (!locks.shut(item)).then_some(item)
}

/// The slot that a click at `height` above the feet is on.
fn clicked(small: bool, height: f32, filled: impl Fn(usize) -> bool) -> usize {
    // A small stand is half as high, and its pieces take more of it.
    let y = if small { height * 2.0 } else { height };
    let pick = |small_value: f32, value: f32| if small { small_value } else { value };
    let within = |low: f32, high: f32| y >= low && y < high;
    let chest = 0.9 + pick(0.3, 0.0);
    if within(0.1, 0.1 + pick(0.8, 0.45)) && filled(FEET) {
        FEET
    } else if within(chest, 0.9 + pick(1.0, 0.7)) && filled(CHEST) {
        CHEST
    } else if within(0.4, 0.4 + pick(1.0, 0.8)) && filled(LEGS) {
        LEGS
    } else if y >= 1.6 && filled(HEAD) {
        HEAD
    } else if !filled(MAIN_HAND) && filled(OFF_HAND) {
        OFF_HAND
    } else {
        MAIN_HAND
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dressed(slots: &[usize], flags: u8) -> Stand {
        let mut stand = Stand {
            flags,
            ..Stand::default()
        };
        for (slot, item) in stand.equipment.iter_mut().enumerate() {
            if slots.contains(&slot) {
                *item = vec![1];
            }
        }
        stand
    }

    const OPEN: Locks = Locks {
        disabled: 0,
        arms: true,
    };

    #[test]
    fn an_empty_hand_takes_what_the_click_points_at() {
        let stand = dressed(&[FEET, LEGS, CHEST, HEAD, OFF_HAND], 0);
        let at = |height| slot_of(&stand, OPEN, None, height);
        assert_eq!(at(0.2), Some(FEET));
        assert_eq!(at(0.7), Some(LEGS));
        assert_eq!(at(1.3), Some(CHEST));
        assert_eq!(at(1.8), Some(HEAD));
        // Between the pieces: the hand that holds something.
        assert_eq!(at(0.05), Some(OFF_HAND));
    }

    #[test]
    fn the_pieces_of_a_small_stand_are_lower() {
        let stand = dressed(&[FEET, HEAD], Stand::SMALL);
        assert_eq!(slot_of(&stand, OPEN, None, 0.9), Some(HEAD));
        assert_eq!(slot_of(&stand, OPEN, None, 0.2), Some(FEET));
    }

    #[test]
    fn a_hand_is_shut_without_arms_and_bits_shut_one_way() {
        let stand = dressed(&[HEAD], 0);
        let armless = Locks {
            arms: false,
            ..OPEN
        };
        assert_eq!(slot_of(&stand, armless, Some(MAIN_HAND), 1.0), None);
        assert_eq!(slot_of(&stand, armless, Some(HEAD), 1.0), Some(HEAD));
        let kept = Locks {
            disabled: 1 << (BIT[HEAD] + TAKING),
            ..OPEN
        };
        assert!(!kept.swaps(HEAD, true, 0));
        assert!(kept.swaps(HEAD, false, 1));
        assert!(!OPEN.swaps(HEAD, true, 2));
        assert!(OPEN.swaps(HEAD, false, 2));
    }
}
