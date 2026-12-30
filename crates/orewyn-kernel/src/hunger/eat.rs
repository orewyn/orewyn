//! Eating and drinking: a food is used for its ticks, then it feeds.

use crate::model::{CombatCommand, GameMode, Hand, PlayerCommand};
use orewyn_contracts::{ItemClaim, Part};

use crate::kernel::combat::{Food, Potion, food};
use crate::kernel::item_events::CONSUME;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What a player is eating.
#[derive(Debug, Clone)]
pub(crate) struct Eating {
    hand: Hand,
    pub(crate) slot: usize,
    item: String,
    /// The vanilla food that the item is, which feeds.
    food: Option<&'static Food>,
    /// The plugin that claims the item decides the rest of what it does.
    claim: Option<ItemClaim>,
    left: u32,
}

impl State {
    /// The player uses the item in a hand: a food that it may eat starts.
    pub(crate) fn start_eating(&mut self, player: EntityId, hand: Hand) {
        let mode = self.game_mode(player);
        let hunger = &self.fighter(player).hunger;
        if mode == GameMode::Spectator || hunger.released || hunger.eating.is_some() {
            return;
        }
        let Some((slot, item)) = self.in_hand(player, hand) else {
            return;
        };
        let claim = self.claims.item(&item);
        let creative = mode == GameMode::Creative;
        let hunger = &mut self.fighter(player).hunger;
        // The table's `cake` is a slice of the block; the item cannot be eaten.
        let food = food(&item).filter(|f| f.name != "cake");
        let ticks = match claim {
            Some(c) => (!c.needs_hunger || creative || hunger.food.food < 20).then_some(c.ticks),
            None => food
                .filter(|f| f.edible(&hunger.food, creative))
                .map(|f| f.ticks),
        };
        hunger.eating = ticks.map(|left| Eating {
            hand,
            slot,
            item,
            food,
            claim,
            left,
        });
    }

    /// Starts eating an item that a plugin claims, whatever else the core does with it.
    /// Returns whether it is one.
    pub(crate) fn eat_claimed(&mut self, player: EntityId, hand: Hand) -> bool {
        let claimed = self
            .in_hand(player, hand)
            .is_some_and(|(_, item)| self.claims.item(&item).is_some());
        if claimed {
            self.start_eating(player, hand);
        }
        claimed
    }

    /// The player let go of its item, or lost it.
    pub(crate) fn stop_eating(&mut self, player: EntityId) {
        self.fighter(player).hunger.eating = None;
    }

    /// The client let go. A use that a plugin still decides on does not start then.
    pub(crate) fn release_food(&mut self, player: EntityId) {
        self.stop_eating(player);
        let waiting = self.actions.awaits_use(player);
        self.fighter(player).hunger.released = waiting;
    }

    /// The hand of the food or drink that the player takes and still holds.
    pub(crate) fn eating_hand(&self, player: EntityId) -> Option<Hand> {
        let eating = self.melee.fighters.get(&player)?.hunger.eating.as_ref()?;
        let held = self.item_in(player, eating.hand.slot())?;
        (held == eating.item).then_some(eating.hand)
    }

    /// Counts down, and feeds when the time is up.
    pub(super) fn tick_eating(&mut self, player: EntityId) {
        let Some(mut eating) = self.fighter(player).hunger.eating.take() else {
            return;
        };
        let held = self.in_hand(player, eating.hand);
        if held.is_none_or(|(slot, item)| slot != eating.slot || item != eating.item) {
            return;
        }
        eating.left -= 1;
        if eating.left > 0 {
            self.fighter(player).hunger.eating = Some(eating);
        } else {
            self.finish_eating(player, eating);
        }
    }

    fn finish_eating(&mut self, player: EntityId, eating: Eating) {
        if self.watched(CONSUME) {
            let item = eating.item.clone();
            self.hold_consume(player, &item, eating);
        } else {
            self.consume(player, &eating);
        }
    }

    /// Feeds a player whose meal the plugins allowed, if it still has it.
    pub(crate) fn apply_consume(
        &mut self,
        player: EntityId,
        eating: &Eating,
    ) -> Result<(), &'static str> {
        let held = self.inventory(player).own.get(eating.slot);
        if held
            .and_then(Option::as_ref)
            .is_none_or(|s| s.kind.name != eating.item)
        {
            return Err("the food is gone");
        }
        self.consume(player, eating);
        Ok(())
    }

    fn consume(&mut self, player: EntityId, eating: &Eating) {
        let roll = chance(self.tick, player);
        // What a claimed item does besides feeding is its plugin's.
        let own = eating.food.filter(|_| eating.claim.is_none());
        // Read before it is used up.
        let potion = own
            .filter(|f| f.name == "potion")
            .and_then(|_| self.held_potion(player, eating.slot));
        if let Some(food) = eating.food
            && self.cfg.parts.on(Part::Hunger)
        {
            let level = &mut self.fighter(player).hunger.food;
            level.eat(food.nutrition, food.saturation_modifier);
        }
        if let Some(food) = own {
            if food.clears_effects() {
                self.take_effects(player, None);
            } else {
                for change in food.effect_changes(&self.fighter(player).living, roll) {
                    self.change_effect(player, change);
                }
            }
        }
        self.used(player, &eating.item);
        let kept = eating.claim.is_some_and(|c| !c.use_up);
        if !kept && self.game_mode(player) != GameMode::Creative {
            self.use_up(player, eating.slot, &eating.item);
        }
        self.send_command(player, PlayerCommand::Combat(CombatCommand::Consumed));
        // Last: a drinker that dies of it has the bottle in what it drops.
        if let Some(potion) = potion {
            self.apply_drink(player, &potion);
        }
        self.send_vitals(player);
    }

    fn held_potion(&self, player: EntityId, slot: usize) -> Option<Potion> {
        let held = self.inventories.players.get(&player)?;
        Some(self.potion_of(held.own.get(slot)?.as_ref()?))
    }

    /// The drinker gets all of the potion's effects.
    fn apply_drink(&mut self, player: EntityId, potion: &Potion) {
        let at = self.feet_of(player).unwrap_or_default();
        for effect in potion.scaled_effects() {
            if self.deaths.is_dead(player) {
                break;
            }
            if effect.effect.is_instant() {
                self.instant(player, Some(player), at, &effect, 1.0);
            } else {
                self.give_effect_to(player, effect);
            }
        }
    }
}

/// A uniform number in `0..1` for the side effect of a food: from the tick and the player, so
/// that a replay agrees.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit an f32")]
fn chance(tick: u64, player: EntityId) -> f32 {
    let mixed = (tick ^ player.0.rotate_left(32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (mixed >> 40) as f32 / (1_u32 << 24) as f32
}
