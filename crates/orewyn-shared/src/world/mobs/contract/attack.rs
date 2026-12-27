//! The byte forms of whom a mob goes for, how it attacks and what it is told of others.

use alloc::vec::Vec;

use super::parts::{point, put_id, put_point, take_id};
use crate::world::StatusEffect;
use crate::world::db::Wire;
use crate::world::mobs::{MobAttack, MobHit, MobNear, MobProjectile, MobShot, MobTarget};

const PROJECTILES: [MobProjectile; 3] = [
    MobProjectile::Arrow,
    MobProjectile::Snowball,
    MobProjectile::SmallFireball,
];

impl Wire for MobNear {
    fn put(&self, out: &mut Vec<u8>) {
        put_id(self.id, out);
        self.kind.put(out);
        put_point(self.feet, out);
        u8::from(self.in_love).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: take_id(input)?,
            kind: Wire::take(input)?,
            feet: point(input)?,
            in_love: u8::take(input)? != 0,
        })
    }
}

impl Wire for MobTarget {
    fn put(&self, out: &mut Vec<u8>) {
        match *self {
            Self::Keep => 0_u8.put(out),
            Self::Nobody => 1_u8.put(out),
            Self::Entity(id) => {
                2_u8.put(out);
                put_id(id, out);
            }
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(match u8::take(input)? {
            0 => Self::Keep,
            1 => Self::Nobody,
            2 => Self::Entity(take_id(input)?),
            _ => return None,
        })
    }
}

impl Wire for StatusEffect {
    fn put(&self, out: &mut Vec<u8>) {
        self.name.put(out);
        self.amplifier.put(out);
        self.duration.cast_unsigned().put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            name: Wire::take(input)?,
            amplifier: u8::take(input)?,
            duration: u32::take(input)?.cast_signed(),
        })
    }
}

impl Wire for MobAttack {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Bite => 0_u8.put(out),
            Self::Hit(hit) => {
                1_u8.put(out);
                hit.damage.put(out);
                hit.effects.put(out);
            }
            Self::Shoot(shot) => {
                2_u8.put(out);
                let kind = PROJECTILES.iter().position(|p| *p == shot.projectile);
                u8::try_from(kind.unwrap_or(0)).unwrap_or(0).put(out);
                put_point(shot.at, out);
                shot.speed.put(out);
                shot.spread.put(out);
            }
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(match u8::take(input)? {
            0 => Self::Bite,
            1 => Self::Hit(MobHit {
                damage: f32::take(input)?,
                effects: Wire::take(input)?,
            }),
            2 => Self::Shoot(MobShot {
                projectile: *PROJECTILES.get(usize::from(u8::take(input)?))?,
                at: point(input)?,
                speed: f32::take(input)?,
                spread: f32::take(input)?,
            }),
            _ => return None,
        })
    }
}
