//! The byte form of [`MobRules`].

use alloc::vec::Vec;

use crate::world::db::Wire;
use crate::world::mobs::{
    BodyArmor, Breeding, Brushing, Grazing, Healing, Laying, MobRules, Repair, Shearing, SpawnGear,
    Taming, Worn,
};

impl Wire for Breeding {
    fn put(&self, out: &mut Vec<u8>) {
        u32::from(self.love).put(out);
        for v in [
            self.rest,
            self.growth,
            self.experience[0],
            self.experience[1],
        ] {
            v.put(out);
        }
        self.item.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            love: u16::try_from(u32::take(input)?).ok()?,
            rest: u32::take(input)?,
            growth: u32::take(input)?,
            experience: [u32::take(input)?, u32::take(input)?],
            item: Wire::take(input)?,
        })
    }
}

impl Wire for Taming {
    fn put(&self, out: &mut Vec<u8>) {
        self.items.put(out);
        self.one_in.put(out);
        u8::from(self.trusts).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            items: Wire::take(input)?,
            one_in: Wire::take(input)?,
            trusts: u8::take(input)? != 0,
        })
    }
}

impl Wire for Healing {
    fn put(&self, out: &mut Vec<u8>) {
        self.item.put(out);
        u32::from(self.health).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            item: Wire::take(input)?,
            health: u16::try_from(u32::take(input)?).ok()?,
        })
    }
}

impl Wire for BodyArmor {
    fn put(&self, out: &mut Vec<u8>) {
        self.items.put(out);
        self.repairs.put(out);
        self.shears_off.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            items: Wire::take(input)?,
            repairs: Wire::take(input)?,
            shears_off: Wire::take(input)?,
        })
    }
}

impl Wire for Repair {
    fn put(&self, out: &mut Vec<u8>) {
        self.item.put(out);
        u32::from(self.durability).put(out);
        self.sound.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            item: Wire::take(input)?,
            durability: u16::try_from(u32::take(input)?).ok()?,
            sound: Wire::take(input)?,
        })
    }
}

impl Wire for Shearing {
    fn put(&self, out: &mut Vec<u8>) {
        self.table.put(out);
        self.becomes.put(out);
        self.worn.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            table: Wire::take(input)?,
            becomes: Wire::take(input)?,
            worn: Wire::take(input)?,
        })
    }
}

impl Wire for Worn {
    fn put(&self, out: &mut Vec<u8>) {
        // A slot goes over the bytes as part of a piece of gear.
        SpawnGear {
            slot: self.slot,
            item: self.item.clone().unwrap_or_default(),
            one_in: 1,
        }
        .put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let gear = SpawnGear::take(input)?;
        Some(Self {
            slot: gear.slot,
            item: (!gear.item.is_empty()).then_some(gear.item),
        })
    }
}

impl Wire for Brushing {
    fn put(&self, out: &mut Vec<u8>) {
        self.item.put(out);
        self.sound.put(out);
        self.wear.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            item: Wire::take(input)?,
            sound: Wire::take(input)?,
            wear: Wire::take(input)?,
        })
    }
}

impl Wire for Grazing {
    fn put(&self, out: &mut Vec<u8>) {
        for flag in [self.plants, self.turf, self.regrows] {
            u8::from(flag).put(out);
        }
        self.growth.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let [plants, turf, regrows] = [(); 3].map(|()| u8::take(input).map(|v| v != 0));
        Some(Self {
            plants: plants?,
            turf: turf?,
            regrows: regrows?,
            growth: u32::take(input)?,
        })
    }
}

impl Wire for Laying {
    fn put(&self, out: &mut Vec<u8>) {
        self.table.put(out);
        self.sound.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            table: Wire::take(input)?,
            sound: Wire::take(input)?,
        })
    }
}

impl Wire for MobRules {
    fn put(&self, out: &mut Vec<u8>) {
        self.breeding.put(out);
        self.taming.put(out);
        u8::from(self.wild_young).put(out);
        self.healing.put(out);
        u8::from(self.tamed_food).put(out);
        self.shearing.put(out);
        self.brushing.put(out);
        self.grazing.put(out);
        self.laying.put(out);
        self.armor.put(out);
        self.gear.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            breeding: Wire::take(input)?,
            taming: Wire::take(input)?,
            wild_young: u8::take(input)? != 0,
            healing: Wire::take(input)?,
            tamed_food: u8::take(input)? != 0,
            shearing: Wire::take(input)?,
            brushing: Wire::take(input)?,
            grazing: Wire::take(input)?,
            laying: Wire::take(input)?,
            armor: Wire::take(input)?,
            gear: Wire::take(input)?,
        })
    }
}
