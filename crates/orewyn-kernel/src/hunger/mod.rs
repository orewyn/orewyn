//! The food of the players: what they did that costs food, what is saved and shown of it, and
//! eating. A plugin heals, starves and feeds
//! ([ADR-0568](../../../../docs/adr/ADR-0568-a-plugin-runs-hunger.md)).

use crate::model::{CombatCommand, GameMode, PlayerCommand, SavedFood};

use crate::kernel::combat::{FoodData, Travel, jump_exhaustion, travel_exhaustion};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod eat;
mod exertion;

pub(crate) use eat::Eating;
pub(crate) use exertion::{Exertion, Spent};

/// The hunger of one player.
#[derive(Debug, Default)]
pub(crate) struct Hunger {
    pub(crate) food: FoodData,
    pub(crate) eating: Option<Eating>,
    /// The client let go before its use was applied.
    pub(crate) released: bool,
    /// What the plugins have not been told it spent.
    spent: Spent,
    /// The health, food and empty saturation that the client was told last.
    told: Option<(f32, u32, bool)>,
}

impl Hunger {
    pub(crate) fn saved(&self) -> SavedFood {
        SavedFood {
            level: self.food.food,
            saturation: self.food.saturation,
            exhaustion: self.food.exhaustion,
            timer: self.food.timer,
        }
    }

    pub(crate) fn restore(&mut self, saved: SavedFood) {
        self.food = FoodData {
            food: saved.level,
            saturation: saved.saturation,
            exhaustion: saved.exhaustion,
            timer: saved.timer,
        };
    }
}

impl State {
    /// Whether the client let go of its item before its use was applied.
    pub(crate) fn food_let_go(&mut self, player: EntityId) -> bool {
        self.fighter(player).hunger.released
    }

    /// Whether the player's game mode costs it food.
    fn gets_hungry(&self, player: EntityId) -> bool {
        let mode = self.worlds.with_row(player, |c| c.mode);
        !matches!(mode, Some(GameMode::Creative | GameMode::Spectator))
    }

    /// Tells the plugins the exhaustion of what a player did.
    pub(crate) fn exhaust(&mut self, player: EntityId, cause: Exertion, amount: f32) {
        if self.gets_hungry(player) {
            self.note_exertion(player, cause, amount);
        }
    }

    /// Exhaustion for a jump.
    pub(crate) fn jumped(&mut self, player: EntityId, sprinting: bool) {
        self.exhaust(player, Exertion::Jump, jump_exhaustion(sprinting));
    }

    /// Exhaustion for one move.
    pub(crate) fn travelled(&mut self, player: EntityId, travel: Travel, by: [f64; 3]) {
        let cause = match travel {
            Travel::Sprinting => Exertion::Sprint,
            _ => Exertion::Swim,
        };
        self.exhaust(player, cause, travel_exhaustion(travel, by));
    }

    /// Tells the client its health and food.
    pub(crate) fn send_vitals(&mut self, player: EntityId) {
        // A death that the plugins decide shows no death screen before they did.
        if self.fighter(player).living.is_dead()
            && !self.deaths.has_died(player)
            && self.watched(crate::kernel::death::DEATH)
        {
            return;
        }
        let fighter = self.fighter(player);
        let health = fighter.living.health.max(0.0);
        let data = fighter.hunger.food;
        fighter.hunger.told = Some((health, data.food, data.saturation == 0.0));
        let vitals = CombatCommand::Health {
            health,
            food: data.food,
            saturation: data.saturation,
        };
        self.send_command(player, PlayerCommand::Combat(vitals));
    }

    /// One tick of eating and of the vitals for every living player.
    pub(crate) fn tick_hunger(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            if self.deaths.is_dead(player) {
                self.inventory(player).emptying = None;
            } else {
                self.tick_emptying(player);
                self.fighter(player).hunger.released = false;
                self.tick_eating(player);
                self.tell_changed_vitals(player);
            }
        }
    }

    fn tell_changed_vitals(&mut self, player: EntityId) {
        if !self.members.contains_key(&player) {
            return;
        }
        let fighter = self.fighter(player);
        let data = fighter.hunger.food;
        let now = (
            fighter.living.health.max(0.0),
            data.food,
            data.saturation == 0.0,
        );
        if fighter.hunger.told.is_some_and(|told| told != now) {
            self.send_vitals(player);
        }
    }

    /// Gives a player who joins the food that it left with.
    pub(crate) fn join_hunger(&mut self, player: EntityId, saved: Option<SavedFood>) {
        if let Some(saved) = saved {
            self.fighter(player).hunger.restore(saved);
        }
        self.send_vitals(player);
    }

    /// What is saved of a player's hunger. One who is dead comes back fed.
    pub(crate) fn saved_food(&self, player: EntityId) -> SavedFood {
        let fighter = self.melee.fighters.get(&player);
        let alive = fighter.filter(|_| !self.deaths.is_dead(player));
        alive.map_or_else(SavedFood::default, |f| f.hunger.saved())
    }
}
