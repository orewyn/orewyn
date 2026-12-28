//! What many mobs of one world sense in one tick: what they share once, then each mob.

use alloc::string::String;
use alloc::vec::Vec;

use super::parts::{maybe, point, put_id, put_maybe, put_point, take_id};
use super::{MobForage, MobPeer, MobPlayer};
use crate::world::db::Wire;
use crate::world::mobs::{MobAttributes, MobClick, MobItem, MobStack};
use crate::world::mobs::{MobNear, MobSenses};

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
    /// The mobs of other types near it.
    pub near: Vec<MobNear>,
    /// Who hit it in the last seconds.
    pub hurt_by: Option<u128>,
    /// The loose items near it that its type wants.
    pub items: Vec<MobItem>,
    /// What it holds in its main hand.
    pub held: Option<MobStack>,
    /// A player who clicked it since its last tick.
    pub clicked: Option<MobClick>,
    /// The players who ride it, the one who steers first.
    pub riders: Vec<u128>,
    /// It has an owner.
    pub tamed: bool,
    /// What it has of its own.
    pub attributes: Option<MobAttributes>,
    /// What its parents have.
    pub parents: Option<[MobAttributes; 2]>,
    /// The variant that it has, by name.
    pub variant: Option<String>,
}

impl MobBatch {
    /// The senses of `mob`, which is one of this batch.
    #[must_use]
    pub fn senses<'a>(&'a self, mob: &'a MobSense) -> MobSenses<'a> {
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
            near: &mob.near,
            hurt_by: mob.hurt_by,
            items: &mob.items,
            held: mob.held.as_ref(),
            clicked: mob.clicked.as_ref(),
            riders: &mob.riders,
            tamed: mob.tamed,
            attributes: mob.attributes,
            parents: mob.parents,
            variant: mob.variant.as_deref(),
        }
    }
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
            self.tamed,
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
        self.near.put(out);
        u8::from(self.hurt_by.is_some()).put(out);
        if let Some(id) = self.hurt_by {
            put_id(id, out);
        }
        self.items.put(out);
        self.held.put(out);
        self.clicked.put(out);
        u8::try_from(self.riders.len()).unwrap_or(0).put(out);
        for &rider in self.riders.iter().take(usize::from(u8::MAX)) {
            put_id(rider, out);
        }
        self.attributes.put(out);
        self.parents.put(out);
        self.variant.put(out);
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
            &mut mob.tamed,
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
        mob.near = Wire::take(input)?;
        mob.hurt_by = match u8::take(input)? {
            0 => None,
            _ => Some(take_id(input)?),
        };
        mob.items = Wire::take(input)?;
        mob.held = Wire::take(input)?;
        mob.clicked = Wire::take(input)?;
        for _ in 0..u8::take(input)? {
            mob.riders.push(take_id(input)?);
        }
        mob.attributes = Wire::take(input)?;
        mob.parents = Wire::take(input)?;
        mob.variant = Wire::take(input)?;
        Some(mob)
    }
}
