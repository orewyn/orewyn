//! Eating and drinking: a food is used for its ticks, then it feeds.

use orewyn_shared::world::ticks::TickRandom;

use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand};

use crate::kernel::combat::{Food, food};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Keeps the random source of food effects apart from others.
const EAT: u64 = 0xEA7;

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
        if mode == GameMode::Spectator || self.fighter(player).hunger.eating.is_some() {
            return;
        }
        let Some((slot, item)) = self.in_hand(player, hand) else {
            return;
        };
        let hunger = &mut self.fighter(player).hunger;
        let eaten = food(&item).filter(|f| f.edible(&hunger.food, mode == GameMode::Creative));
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
        let mut random = TickRandom::new(&[EAT, player.0, self.tick]);
        #[expect(
            clippy::cast_precision_loss,
            reason = "24 bits, which an f32 holds exactly"
        )]
        let roll = (random.next_u64() >> 40) as f32 / (1_u32 << 24) as f32;
        let fighter = self.fighter(player);
        eating
            .food
            .consume(&mut fighter.hunger.food, &mut fighter.living, roll);
        let item = format!("minecraft:{}", eating.food.name);
        self.count(player, StatType::Used, &item, 1);
        if self.game_mode(player) != GameMode::Creative {
            self.use_up(player, eating.slot, &item);
        }
        self.send_vitals(player);
    }
}
