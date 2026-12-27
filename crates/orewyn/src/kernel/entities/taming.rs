//! Taming an animal, and telling a tamed one to sit and stand. Which item tames a type is
//! the mob's ([`orewyn_shared::world::mobs::NativeMobs`]).

use orewyn_shared::world::mobs::Tame;
use orewyn_shared::world::ticks::TickRandom;

use super::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, GameMode, Hand, MetadataValue};

/// The metadata of `TamableAnimal`: its flags and its owner.
const FLAGS: u8 = 18;
const OWNER: u8 = 19;
const SITS: i8 = 0x01;
const TAMED: i8 = 0x04;
/// The entity events that show smoke and hearts.
const SMOKE: i8 = 6;
const HEARTS: i8 = 7;
/// One use of the item in this many tames.
const ONE_IN: u32 = 3;
const SALT: u64 = 0x7461_6d65;

impl Entity {
    /// Takes an owner, and shows it.
    pub(super) fn tamed(&mut self, tame: Tame) {
        self.tame = Some(tame);
        let was = self.metadata.iter().find(|(index, _)| *index == FLAGS);
        let others = match was {
            Some((_, MetadataValue::Byte(bits))) => bits & !(SITS | TAMED),
            _ => 0,
        };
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

    /// Gives a baby the owner of its parent. It is born standing.
    pub(super) fn born_tamed(&mut self, parent: Option<Tame>) {
        if let Some(tame) = parent {
            self.tamed(Tame {
                sitting: false,
                ..tame
            });
        }
    }
}

impl State {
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
        let Some(e) = self.entities.all.get_mut(&target) else {
            return false;
        };
        if let Some(tame) = e.tame {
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
        let taming_item = self
            .chunks
            .get(&used.world)
            .and_then(|c| c.providers.mobs.as_ref())
            .and_then(|m| m.tamed_by(used.kind));
        // An angry one takes no food.
        if self
            .entities
            .all
            .get(&target)
            .is_some_and(|e| e.anger.is_some())
        {
            return false;
        }
        let held = used
            .held
            .filter(|(_, item)| Some(item.as_str()) == taming_item);
        let Some((slot, item)) = held else {
            return false;
        };
        let mut random = TickRandom::new(&[self.tick, SALT, target.0]);
        let tamed = random.next_below(ONE_IN) == 0;
        if tamed {
            let owner = uuid.into_bytes();
            if let Some(e) = self.entities.all.get_mut(&target) {
                e.tamed(Tame {
                    owner,
                    sitting: true,
                });
                e.natural = None;
                // It has the health of a tamed one, all of it.
                e.wounds.health = None;
            }
            let kind = format!("minecraft:{}", used.kind);
            self.deed(player, || Deed::TamedAnimal(kind));
        }
        let status = if tamed { HEARTS } else { SMOKE };
        self.tracking.status(used.world, target, status);
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, slot, &item);
        }
        true
    }
}
