//! What many mobs of one world sense in one tick: what they share once, then each mob.

use alloc::string::String;
use alloc::vec::Vec;

use super::{MobForage, MobPeer, MobPlayer};
use crate::world::db::Wire;
use crate::world::mobs::{MobHive, MobSenses, MobSurroundings};

/// The mobs of one world that act in a tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MobBatch {
    /// The players of the world.
    pub players: Vec<MobPlayer>,
    /// The mobs by type, without `minecraft:`, as the others of a type see them.
    pub peers: Vec<(String, Vec<MobPeer>)>,
    /// The feet of the undead mobs.
    pub undead: Vec<[f64; 3]>,
    /// The feet of the mobs that others run from.
    pub feared: Vec<[f64; 3]>,
    /// The mobs that choose now, in the order in which their answers are applied.
    pub mobs: Vec<MobSense>,
}

/// What one mob senses besides what its batch holds. The fields are those of [`MobSenses`].
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
pub struct MobSense {
    /// The host's number for the mob, which stays while it is loaded.
    pub number: u64,
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// The seed of its mind, the same for as long as the mob lives.
    pub seed: u64,
    /// Where its feet are.
    pub feet: [f64; 3],
    /// Where its body faces, in degrees.
    pub yaw: f32,
    /// Its width, height and eye height.
    pub size: [f32; 3],
    /// It stands on a block.
    pub on_ground: bool,
    /// Tells it apart from its peers.
    pub id: u128,
    /// It is a baby.
    pub baby: bool,
    /// It is in love.
    pub in_love: bool,
    /// The feet of whoever holds its leash.
    pub leash: Option<[f64; 3]>,
    /// It was hurt a moment ago.
    pub hurt: bool,
    /// Something alive hit it in the last seconds.
    pub attacked: bool,
    /// It is rolled up.
    pub curled: bool,
    /// It was told to sit.
    pub sitting: bool,
    /// The feet of its owner.
    pub owner: Option<[f64; 3]>,
    /// The feet of the player who hurt it.
    pub threat: Option<[f64; 3]>,
    /// The feet of whom it is angry at.
    pub target: Option<[f64; 3]>,
    /// It sees whom it goes for now.
    pub sees_target: bool,
    /// Something lit its fuse for good.
    pub ignited: bool,
    /// For a mob that lives in a hive.
    pub forage: Option<MobForage>,
    /// It breaks wooden doors now.
    pub breaks_doors: bool,
}

impl MobBatch {
    /// The senses of `mob`, which is one of this batch.
    #[must_use]
    pub fn senses<'a>(&'a self, mob: &MobSense) -> MobSenses<'a> {
        MobSenses {
            feet: mob.feet,
            yaw: mob.yaw,
            size: mob.size,
            on_ground: mob.on_ground,
            players: &self.players,
            id: mob.id,
            baby: mob.baby,
            in_love: mob.in_love,
            peers: self
                .peers
                .iter()
                .find(|(kind, _)| *kind == mob.kind)
                .map_or(&[], |(_, peers)| peers.as_slice()),
            leash: mob.leash,
            hurt: mob.hurt,
            attacked: mob.attacked,
            curled: mob.curled,
            undead: &self.undead,
            sitting: mob.sitting,
            owner: mob.owner,
            threat: mob.threat,
            target: mob.target,
            sees_target: mob.sees_target,
            ignited: mob.ignited,
            feared: &self.feared,
            forage: mob.forage,
            breaks_doors: mob.breaks_doors,
        }
    }
}

pub(super) fn put_point<T: Wire + Copy>(point: [T; 3], out: &mut Vec<u8>) {
    point.iter().for_each(|v| v.put(out));
}

pub(super) fn point<T: Wire>(input: &mut &[u8]) -> Option<[T; 3]> {
    Some([T::take(input)?, T::take(input)?, T::take(input)?])
}

pub(super) fn put_maybe<T: Wire + Copy>(value: Option<[T; 3]>, out: &mut Vec<u8>) {
    u8::from(value.is_some()).put(out);
    if let Some(v) = value {
        put_point(v, out);
    }
}

pub(super) fn maybe<T: Wire>(input: &mut &[u8]) -> Option<Option<[T; 3]>> {
    match u8::take(input)? {
        0 => Some(None),
        _ => point(input).map(Some),
    }
}

fn put_id(id: u128, out: &mut Vec<u8>) {
    out.extend_from_slice(&id.to_le_bytes());
}

fn take_id(input: &mut &[u8]) -> Option<u128> {
    let (head, rest) = input.split_at_checked(16)?;
    *input = rest;
    head.try_into().ok().map(u128::from_le_bytes)
}

impl Wire for MobPlayer {
    fn put(&self, out: &mut Vec<u8>) {
        put_id(self.id, out);
        put_point(self.feet, out);
        self.eye_y.put(out);
        self.held.iter().for_each(|item| item.put(out));
        u8::from(self.frightening).put(out);
        u8::from(self.harmless).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: take_id(input)?,
            feet: point(input)?,
            eye_y: f64::take(input)?,
            held: [Wire::take(input)?, Wire::take(input)?],
            frightening: u8::take(input)? != 0,
            harmless: u8::take(input)? != 0,
        })
    }
}

impl Wire for MobPeer {
    fn put(&self, out: &mut Vec<u8>) {
        put_id(self.id, out);
        put_point(self.feet, out);
        u8::from(self.baby).put(out);
        u8::from(self.in_love).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            id: take_id(input)?,
            feet: point(input)?,
            baby: u8::take(input)? != 0,
            in_love: u8::take(input)? != 0,
        })
    }
}

impl Wire for MobForage {
    fn put(&self, out: &mut Vec<u8>) {
        u8::from(self.nectar).put(out);
        u8::from(self.homeward).put(out);
        u8::from(self.found.is_some()).put(out);
        if let Some(found) = self.found {
            put_maybe(found.flower, out);
            u8::from(found.hive.is_some()).put(out);
            if let Some(hive) = found.hive {
                put_point(hive.hive, out);
                put_point(hive.door, out);
            }
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let nectar = u8::take(input)? != 0;
        let homeward = u8::take(input)? != 0;
        let mut found = None;
        if u8::take(input)? != 0 {
            let flower = maybe(input)?;
            let hive = match u8::take(input)? {
                0 => None,
                _ => Some(MobHive {
                    hive: point_i32(input)?,
                    door: point_i32(input)?,
                }),
            };
            found = Some(MobSurroundings { flower, hive });
        }
        Some(Self {
            nectar,
            homeward,
            found,
        })
    }
}

fn point_i32(input: &mut &[u8]) -> Option<[i32; 3]> {
    point(input)
}

impl Wire for MobSense {
    fn put(&self, out: &mut Vec<u8>) {
        self.number.put(out);
        self.kind.put(out);
        self.seed.put(out);
        put_point(self.feet, out);
        self.yaw.put(out);
        put_point(self.size, out);
        put_id(self.id, out);
        let flags = [
            self.on_ground,
            self.baby,
            self.in_love,
            self.hurt,
            self.attacked,
            self.curled,
            self.sitting,
            self.sees_target,
            self.ignited,
            self.breaks_doors,
        ];
        let bits = flags
            .iter()
            .enumerate()
            .fold(0_u32, |all, (n, &on)| all | (u32::from(on) << n));
        bits.put(out);
        for at in [self.leash, self.owner, self.threat, self.target] {
            put_maybe(at, out);
        }
        self.forage.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let mut mob = Self {
            number: Wire::take(input)?,
            kind: Wire::take(input)?,
            seed: Wire::take(input)?,
            feet: point(input)?,
            yaw: f32::take(input)?,
            size: point(input)?,
            id: take_id(input)?,
            ..Self::default()
        };
        let bits = u32::take(input)?;
        let flags = [
            &mut mob.on_ground,
            &mut mob.baby,
            &mut mob.in_love,
            &mut mob.hurt,
            &mut mob.attacked,
            &mut mob.curled,
            &mut mob.sitting,
            &mut mob.sees_target,
            &mut mob.ignited,
            &mut mob.breaks_doors,
        ];
        for (n, flag) in flags.into_iter().enumerate() {
            *flag = bits & (1 << n) != 0;
        }
        for at in [
            &mut mob.leash,
            &mut mob.owner,
            &mut mob.threat,
            &mut mob.target,
        ] {
            *at = maybe(input)?;
        }
        mob.forage = Wire::take(input)?;
        Some(mob)
    }
}

impl Wire for MobBatch {
    fn put(&self, out: &mut Vec<u8>) {
        self.players.put(out);
        self.peers.put(out);
        for points in [&self.undead, &self.feared] {
            u32::try_from(points.len()).unwrap_or(u32::MAX).put(out);
            points.iter().for_each(|&p| put_point(p, out));
        }
        self.mobs.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        let players = Wire::take(input)?;
        let peers = Wire::take(input)?;
        let [undead, feared] = [(); 2].map(|()| {
            let n = u32::take(input)?;
            (0..n).map(|_| point(input)).collect::<Option<Vec<_>>>()
        });
        Some(Self {
            players,
            peers,
            undead: undead?,
            feared: feared?,
            mobs: Wire::take(input)?,
        })
    }
}
