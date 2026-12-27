//! The byte forms of the items and clicks of a mob.

use super::parts::{point, put_id, put_point, take_id};
use crate::world::db::Wire;
use crate::world::mobs::{ClickAnswer, GearSlot, MobClick, MobItem, MobStack, SpawnGear};
use alloc::vec::Vec;

const SLOTS: [GearSlot; 6] = [
    GearSlot::MainHand,
    GearSlot::OffHand,
    GearSlot::Feet,
    GearSlot::Legs,
    GearSlot::Chest,
    GearSlot::Head,
];

impl Wire for MobItem {
    fn put(&self, out: &mut Vec<u8>) {
        put_id(self.id, out);
        put_point(self.feet, out);
        self.item.put(out);
        self.count.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: take_id(input)?,
            feet: point(input)?,
            item: Wire::take(input)?,
            count: u8::take(input)?,
        })
    }
}

impl Wire for MobStack {
    fn put(&self, out: &mut Vec<u8>) {
        self.item.put(out);
        self.count.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            item: Wire::take(input)?,
            count: u8::take(input)?,
        })
    }
}

impl Wire for MobClick {
    fn put(&self, out: &mut Vec<u8>) {
        put_id(self.player, out);
        self.item.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            player: take_id(input)?,
            item: Wire::take(input)?,
        })
    }
}

impl Wire for ClickAnswer {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Use => 0_u8.put(out),
            Self::Become(item) => {
                1_u8.put(out);
                item.put(out);
            }
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(match u8::take(input)? {
            0 => Self::Use,
            1 => Self::Become(Wire::take(input)?),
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
