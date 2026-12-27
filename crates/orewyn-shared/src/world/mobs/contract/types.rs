//! The byte form of [`MobType`].

use alloc::vec::Vec;

use super::{MobType, Monster};
use crate::world::db::Wire;

impl Wire for Monster {
    fn put(&self, out: &mut Vec<u8>) {
        self.follow_range.put(out);
        self.armor.put(out);
        for v in &self.experience {
            v.put(out);
        }
        u8::from(self.undead).put(out);
        u8::from(self.burns).put(out);
        u8::from(self.alerts).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let follow_range = f64::take(input)?;
        let armor = f64::take(input)?;
        let experience = [u32::take(input)?, u32::take(input)?];
        let [undead, burns, alerts] = [(); 3].map(|()| u8::take(input).map(|v| v != 0));
        Some(Self {
            follow_range,
            armor,
            experience,
            undead: undead?,
            burns: burns?,
            alerts: alerts?,
        })
    }
}

impl Wire for MobType {
    fn put(&self, out: &mut Vec<u8>) {
        self.kind.put(out);
        self.eats.put(out);
        self.health.put(out);
        self.bite.put(out);
        self.monster.put(out);
        u8::from(self.leashes).put(out);
        u8::from(self.swells).put(out);
        self.forages.put(out);
        self.rules.put(out);
        self.wants.put(out);
        self.clicks.put(out);
        self.mount.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            kind: Wire::take(input)?,
            eats: Wire::take(input)?,
            health: Wire::take(input)?,
            bite: Wire::take(input)?,
            monster: Wire::take(input)?,
            leashes: u8::take(input)? != 0,
            swells: u8::take(input)? != 0,
            forages: Wire::take(input)?,
            rules: Wire::take(input)?,
            wants: Wire::take(input)?,
            clicks: Wire::take(input)?,
            mount: Wire::take(input)?,
        })
    }
}
