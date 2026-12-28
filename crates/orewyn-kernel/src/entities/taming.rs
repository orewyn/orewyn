//! Taming an animal, and telling a tamed one to sit and stand. Which item tames a type, and
//! how often, are its rules ([`orewyn_shared::world::mobs::MobRules`]).

use orewyn_shared::world::mobs::{Tame, is_horse_kin};
use orewyn_shared::world::ticks::TickRandom;

use super::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, GameMode, Hand, MetadataValue};

/// The metadata of `TamableAnimal`: its flags and its owner.
pub(super) const FLAGS: u8 = 18;
const OWNER: u8 = 19;
const SITS: i8 = 0x01;
const TAMED: i8 = 0x04;
/// That of `AbstractHorse`, in the same flags.
pub(super) const HORSE_TAMED: i8 = 0x02;
/// The entity events that show smoke and hearts.
const SMOKE: i8 = 6;
const HEARTS: i8 = 7;
/// Those of an ocelot, and its own flag of trust.
const OCELOT_SMOKE: i8 = 40;
const OCELOT_HEARTS: i8 = 41;
const TRUSTING: u8 = 18;
const SALT: u64 = 0x7461_6d65;

impl Entity {
    /// Takes an owner, and shows it.
    pub(super) fn tamed(&mut self, tame: Tame) {
        self.tame = Some(tame);
        // Only an ocelot's client has a flag to show trust with.
        if tame.is_trust() {
            if self.kind.info().is_some_and(|k| k.name == "ocelot") {
                self.describe(vec![(TRUSTING, MetadataValue::Bool(true))]);
            }
            return;
        }
        let horse = self.kind.info().is_some_and(|k| is_horse_kin(k.name));
        let was = self.metadata.iter().find(|(index, _)| *index == FLAGS);
        let bits = match was {
            Some((_, MetadataValue::Byte(bits))) => *bits,
            _ => 0,
        };
        // Its client has no owner to read, and another value at that index.
        if horse {
            self.describe(vec![(FLAGS, MetadataValue::Byte(bits | HORSE_TAMED))]);
            return;
        }
        let others = bits & !(SITS | TAMED);
        let sits = if tame.sitting { SITS } else { 0 };
        let owner = uuid::Uuid::from_bytes(tame.owner);
        self.describe(vec![
            (FLAGS, MetadataValue::Byte(others | TAMED | sits)),
            (OWNER, MetadataValue::Owner(owner)),
        ]);
    }
}

impl Entity {
    /// A hurt animal is out of love, and a tamed one no longer sits, whoever runs its mind.
    pub(super) fn disturbed(&mut self) {
        self.life.love = 0;
        self.stand_up();
    }

    pub(super) fn stand_up(&mut self) {
        if let Some(tame) = self.tame.filter(|t| t.sitting) {
            self.tamed(Tame {
                sitting: false,
                ..tame
            });
        }
    }

    /// Gives a baby the owner of its parent. It is born standing. Trust is not inherited.
    pub(super) fn born_tamed(&mut self, parent: Option<Tame>) {
        if let Some(tame) = parent.filter(|t| !t.is_trust()) {
            self.tamed(Tame {
                sitting: false,
                ..tame
            });
        }
    }
}

impl State {
    /// Gives a summoned mob the owner and the love that its data names.
    pub(crate) fn set_bond(&mut self, id: EntityId, tame: Option<([u8; 16], bool)>, love: u16) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        e.life.love = love;
        if let Some((owner, sitting)) = tame {
            e.tamed(Tame { owner, sitting });
            e.natural = None;
        }
    }

    /// The mind of `id` says that the rider who steers it has tamed it. One without a rider
    /// or with an owner stays as it is.
    pub(super) fn break_in(&mut self, id: EntityId) {
        let Some(&rider) = self.entities.riding.riders(id).first() else {
            return;
        };
        let Some(uuid) = self.player_uuid(rider) else {
            return;
        };
        let wild = |e: &&mut Entity| e.tame.is_none() && !e.wounds.is_dying();
        let Some(e) = self.entities.all.get_mut(&id).filter(wild) else {
            return;
        };
        e.tamed(Tame {
            owner: uuid.into_bytes(),
            sitting: false,
        });
        e.natural = None;
        let world = e.world().clone();
        let kind = e.kind.info().map(|k| format!("minecraft:{}", k.name));
        self.tracking.status(world, id, HEARTS);
        if let Some(kind) = kind {
            self.deed(rider, || Deed::TamedAnimal(kind));
        }
    }

    /// Shows the smoke of a wild mount that throws off its rider.
    pub(super) fn balks(&mut self, id: EntityId) {
        let wild = self.mount_of(id).is_some_and(|m| m.breaks_in);
        let e = self.entities.all.get(&id);
        let ridden = !self.entities.riding.riders(id).is_empty();
        if let Some(world) = e
            .filter(|e| wild && ridden && e.tame.is_none())
            .map(|e| e.world().clone())
        {
            self.tracking.status(world, id, SMOKE);
        }
    }

    /// Returns whether a player's use of an animal tamed it, tried to, or told it to sit
    /// or stand.
    pub(super) fn tame_or_order(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let Some(uuid) = self.player_uuid(player) else {
            return false;
        };
        // A mount or a horse is ridden, not told to sit.
        let ridden = self.mount_of_grown(target).is_some() || is_horse_kin(used.kind);
        let Some(e) = self.entities.all.get_mut(&target) else {
            return false;
        };
        if let Some(tame) = e.tame {
            if ridden {
                return false;
            }
            // Only the main hand, so that one click of a client gives one order.
            if tame.owner != uuid.into_bytes() || hand != Hand::Main {
                return false;
            }
            e.tamed(Tame {
                sitting: !tame.sitting,
                ..tame
            });
            return true;
        }
        let taming = self.mob_rules(&used.world, used.kind).taming;
        // An angry one takes no food.
        if self
            .entities
            .all
            .get(&target)
            .is_some_and(|e| e.anger.is_some())
        {
            return false;
        }
        let (Some((slot, item)), Some(taming)) = (used.held, taming) else {
            return false;
        };
        if !taming.items.contains(&item) {
            return false;
        }
        let mut random = TickRandom::new(&[self.tick, SALT, target.0]);
        let tamed = random.next_below(taming.one_in) == 0;
        if tamed {
            let tame = if taming.trusts {
                Tame::TRUSTING
            } else {
                Tame {
                    owner: uuid.into_bytes(),
                    sitting: !ridden,
                }
            };
            if let Some(e) = self.entities.all.get_mut(&target) {
                e.tamed(tame);
                e.natural = None;
                // It has the health of a tamed one, all of it.
                e.wounds.health = None;
            }
            // Vanilla counts no ocelot as tamed.
            if !taming.trusts {
                let kind = format!("minecraft:{}", used.kind);
                self.deed(player, || Deed::TamedAnimal(kind));
            }
        }
        let status = match (tamed, taming.trusts) {
            (true, false) => HEARTS,
            (false, false) => SMOKE,
            (true, true) => OCELOT_HEARTS,
            (false, true) => OCELOT_SMOKE,
        };
        self.tracking.status(used.world, target, status);
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, slot, &item);
        }
        true
    }
}
