//! The byte forms of the items and clicks of a mob.

use crate::world::db::Wire;
use crate::world::db::records;
use crate::world::mobs::{ClickAnswer, GearSlot, MobClick, MobItem, MobStack, SpawnGear};
use alloc::vec::Vec;

const SLOTS: [GearSlot; 8] = [
    GearSlot::MainHand,
    GearSlot::OffHand,
    GearSlot::Feet,
    GearSlot::Legs,
    GearSlot::Chest,
    GearSlot::Head,
    GearSlot::Body,
    GearSlot::Saddle,
];

records! {
    MobItem { id, feet, item, count }
    MobStack { item, count }
    MobClick { player, item }
}

impl Wire for ClickAnswer {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Use => 0_u8.put(out),
            Self::Become(item) => {
                1_u8.put(out);
                item.put(out);
            }
            Self::Give => 2_u8.put(out),
            Self::Take => 3_u8.put(out),
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(match u8::take(input)? {
            0 => Self::Use,
            1 => Self::Become(Wire::take(input)?),
            2 => Self::Give,
            3 => Self::Take,
            _ => return None,
        })
    }
}

impl Wire for SpawnGear {
    fn put(&self, out: &mut Vec<u8>) {
        let slot = SLOTS.iter().position(|s| *s == self.slot);
        u8::try_from(slot.unwrap_or(0)).unwrap_or(0).put(out);
        self.item.put(out);
        self.one_in.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            slot: *SLOTS.get(usize::from(u8::take(input)?))?,
            item: Wire::take(input)?,
            one_in: u32::take(input)?,
        })
    }
}
