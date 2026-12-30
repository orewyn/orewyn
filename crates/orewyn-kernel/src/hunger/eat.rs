//! Eating and drinking: a food is used for its ticks, then it feeds.

use crate::model::item::PotionContents;
use crate::model::{
    CombatCommand, Effect, EffectInstance, GameMode, Hand, NamedSound, PlayerCommand, SoundCategory,
};
use orewyn_contracts::Part;

use crate::kernel::combat::{Food, Potion, food};
use crate::kernel::item_events::CONSUME;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How long the bad omen of an ominous bottle lasts.
const OMEN_TICKS: i32 = 120_000;

/// What a player is eating.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Eating {
    hand: Hand,
    slot: usize,
    food: &'static Food,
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
        let hunger = &mut self.fighter(player).hunger;
        // The table's `cake` is a slice of the block; the item cannot be eaten.
        let eaten = food(&item)
            .filter(|f| f.name != "cake" && f.edible(&hunger.food, mode == GameMode::Creative));
        hunger.eating = eaten.map(|food| Eating {
            hand,
            slot,
            food,
            left: food.ticks,
        });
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
        let eating = self.melee.fighters.get(&player)?.hunger.eating?;
        let held = self.item_in(player, eating.hand.slot())?;
        (held.trim_start_matches("minecraft:") == eating.food.name).then_some(eating.hand)
    }

    /// Counts down, and feeds when the time is up.
    pub(super) fn tick_eating(&mut self, player: EntityId) {
        let Some(mut eating) = self.fighter(player).hunger.eating else {
            return;
        };
        let held = self.in_hand(player, eating.hand);
        let same = |(slot, item): &(usize, String)| {
            *slot == eating.slot && item.trim_start_matches("minecraft:") == eating.food.name
        };
        if !held.as_ref().is_some_and(same) {
            return self.stop_eating(player);
        }
        eating.left -= 1;
        let done = eating.left == 0;
        self.fighter(player).hunger.eating = (!done).then_some(eating);
        if done {
            self.finish_eating(player, eating);
        }
    }

    fn finish_eating(&mut self, player: EntityId, eating: Eating) {
        if self.watched(CONSUME) {
            let item = eating.item();
            self.hold_consume(player, &item, eating);
        } else {
            self.consume(player, eating);
        }
    }

    /// Feeds a player whose meal the plugins allowed, if it still has it.
    pub(crate) fn apply_consume(
        &mut self,
        player: EntityId,
        eating: Eating,
    ) -> Result<(), &'static str> {
        let held = self.inventory(player).own.get(eating.slot);
        let item = eating.item();
        if held
            .and_then(Option::as_ref)
            .is_none_or(|s| s.kind.name != item)
        {
            return Err("the food is gone");
        }
        self.consume(player, eating);
        Ok(())
    }

    fn consume(&mut self, player: EntityId, eating: Eating) {
        let roll = chance(self.tick, player);
        // Read before it is used up.
        let drink = self.held_drink(player, eating);
        let feeds = self.cfg.parts.on(Part::Hunger);
        let fighter = self.fighter(player);
        if feeds {
            let food = &mut fighter.hunger.food;
            food.eat(eating.food.nutrition, eating.food.saturation_modifier);
        }
        if eating.food.clears_effects() {
            self.take_effects(player, None);
        } else {
            for change in eating.food.effect_changes(&fighter.living, roll) {
                self.change_effect(player, change);
            }
        }
        let item = eating.item();
        self.used(player, &item);
        if self.game_mode(player) != GameMode::Creative {
            self.use_up(player, eating.slot, &item);
        }
        self.send_command(player, PlayerCommand::Combat(CombatCommand::Consumed));
        // Last: a drinker that dies of it has the bottle in what it drops.
        if let Some(drink) = drink {
            self.apply_drink(player, &drink);
        }
        if eating.food.name == "ominous_bottle" {
            self.dispose_sound(player);
        }
        self.send_vitals(player);
    }

    /// The effects that the stack of a drink gives.
    fn held_drink(&self, player: EntityId, eating: Eating) -> Option<Potion> {
        let held = self.inventories.players.get(&player)?;
        let stack = held.own.get(eating.slot)?.as_ref()?;
        match eating.food.name {
            "potion" => Some(self.potion_of(stack)),
            "ominous_bottle" => {
                let format = self.inventories.data.format.as_ref();
                let level = format.map_or(0, |f| f.ominous_amplifier(&stack.components));
                let mut omen = EffectInstance::new(Effect::BadOmen, level, OMEN_TICKS);
                omen.particles = false;
                let contents = PotionContents {
                    custom_effects: vec![omen],
                    ..PotionContents::default()
                };
                Some(Potion::of(contents, 1.0))
            }
            _ => None,
        }
    }

    /// The bottle breaks, which those around hear.
    fn dispose_sound(&mut self, player: EntityId) {
        let (Some(at), Some(world)) = (self.feet_of(player), self.members.get(&player).cloned())
        else {
            return;
        };
        let sound = NamedSound {
            name: "minecraft:item.ominous_bottle.dispose".to_owned(),
            category: SoundCategory::Player,
            volume: 1.0,
            pitch: 1.0,
            seed: self.tick.cast_signed(),
        };
        self.play_named(&world, at, &sound);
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

impl Eating {
    fn item(self) -> String {
        format!("minecraft:{}", self.food.name)
    }
}

/// A uniform number in `0..1` for the side effect of a food: from the tick and the player, so
/// that a replay agrees.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit an f32")]
fn chance(tick: u64, player: EntityId) -> f32 {
    let mixed = (tick ^ player.0.rotate_left(32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (mixed >> 40) as f32 / (1_u32 << 24) as f32
}
