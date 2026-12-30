//! Hunger, saturation, exhaustion, natural healing and starvation.

use super::living::Living;
use super::source::Difficulty;

/// The starvation damage this tick asks for, as `minecraft:starve`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Starve(pub f32);

/// The movement that costs food. Walking, crouching, climbing, flying and
/// sprinting in the air cost nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    /// In the swimming pose.
    Swimming,
    /// Not swimming, the eyes under water.
    Submerged,
    /// In water, the eyes above it.
    Wading,
    /// Sprinting on the ground.
    Sprinting,
}

/// The hunger state of a player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoodData {
    /// Food points, 0 to 20.
    pub food: u32,
    /// Saturation, never above the food points after eating.
    pub saturation: f32,
    /// Exhaustion; every 4 cost a point.
    pub exhaustion: f32,
    /// Counts to the next heal or starvation.
    pub timer: u32,
}

impl Default for FoodData {
    fn default() -> Self {
        Self {
            food: 20,
            saturation: 5.0,
            exhaustion: 0.0,
            timer: 0,
        }
    }
}

impl FoodData {
    /// No food and no exhaustion, to work out what one action costs.
    pub(crate) fn empty() -> Self {
        Self {
            food: 0,
            saturation: 0.0,
            exhaustion: 0.0,
            timer: 0,
        }
    }

    /// Eats `nutrition` points with a saturation modifier.
    pub fn eat(&mut self, nutrition: u32, saturation_modifier: f32) {
        #[expect(clippy::cast_precision_loss, reason = "food values are small")]
        let gained = nutrition as f32 * saturation_modifier * 2.0;
        self.food = self.food.saturating_add(nutrition).min(20);
        #[expect(clippy::cast_precision_loss, reason = "at most 20")]
        let cap = self.food as f32;
        self.saturation = (self.saturation + gained).clamp(0.0, cap);
    }

    /// Adds exhaustion, up to 40.
    pub fn exhaust(&mut self, amount: f32) {
        self.exhaustion = (self.exhaustion + amount).min(40.0);
    }

    /// Exhaustion for jumping.
    pub fn jump(&mut self, sprinting: bool) {
        self.exhaust(if sprinting { 0.2 } else { 0.05 });
    }

    /// Exhaustion for `centimetres` of sprinting on the ground (horizontal).
    pub fn sprint(&mut self, centimetres: u16) {
        self.exhaust(0.1 * f32::from(centimetres) * 0.01);
    }

    /// Exhaustion for `centimetres` of swimming or moving in water.
    pub fn swim(&mut self, centimetres: u16) {
        self.exhaust(0.01 * f32::from(centimetres) * 0.01);
    }

    /// Exhaustion for one movement of `[x, y, z]` blocks, counted in whole
    /// centimetres as vanilla's movement statistics do. A passenger is not
    /// counted.
    pub fn travel(&mut self, travel: Travel, [x, y, z]: [f64; 3]) {
        let squared = match travel {
            Travel::Swimming | Travel::Submerged => x * x + y * y + z * z,
            Travel::Wading | Travel::Sprinting => x * x + z * z,
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Java: Math.round((float) sqrt * 100), never negative"
        )]
        let centimetres = (squared.sqrt() as f32 * 100.0).round() as u16;
        match travel {
            Travel::Sprinting => self.sprint(centimetres),
            _ => self.swim(centimetres),
        }
    }

    /// Enough food to start or keep sprinting.
    #[must_use]
    pub fn can_sprint(&self) -> bool {
        self.food > 6
    }

    /// One tick: spends exhaustion, then heals or starves `living`.
    /// `natural_regeneration` is the game rule.
    pub fn tick(
        &mut self,
        living: &mut Living,
        difficulty: Difficulty,
        natural_regeneration: bool,
    ) -> Option<Starve> {
        self.spend_exhaustion(difficulty);
        let heals = natural_regeneration && living.can_heal();
        if heals && self.saturation > 0.0 && self.food >= 20 {
            if self.count_to(10) {
                let spent = self.saturation.min(6.0);
                living.heal(spent / 6.0);
                self.exhaust(spent);
            }
        } else if heals && self.food >= 18 {
            if self.count_to(80) {
                living.heal(1.0);
                self.exhaust(6.0);
            }
        } else if self.food == 0 {
            if self.count_to(80) && starves(living.health, difficulty) {
                return Some(Starve(1.0));
            }
        } else {
            self.timer = 0;
        }
        None
    }

    /// Takes a point of saturation, or else of food, for every 4 of exhaustion.
    fn spend_exhaustion(&mut self, difficulty: Difficulty) {
        if self.exhaustion <= 4.0 {
            return;
        }
        self.exhaustion -= 4.0;
        if self.saturation > 0.0 {
            self.saturation = (self.saturation - 1.0).max(0.0);
        } else if difficulty != Difficulty::Peaceful {
            self.food = self.food.saturating_sub(1);
        }
    }

    /// Counts a tick; true, and restarts, at `target`.
    fn count_to(&mut self, target: u32) -> bool {
        self.timer += 1;
        let reached = self.timer >= target;
        if reached {
            self.timer = 0;
        }
        reached
    }
}

/// Whether starvation still hurts a player with this much `health`.
fn starves(health: f32, difficulty: Difficulty) -> bool {
    let lethal = match difficulty {
        Difficulty::Hard => true,
        Difficulty::Normal => health > 1.0,
        Difficulty::Peaceful | Difficulty::Easy => false,
    };
    health > 10.0 || lethal
}

/// The extra recovery of a player on peaceful, only while the game rule
/// `natural_regeneration` is on. `age` is the player's tick count.
pub fn peaceful_regeneration(
    food: &mut FoodData,
    living: &mut Living,
    age: u64,
    natural_regeneration: bool,
) {
    if !natural_regeneration {
        return;
    }
    if age.is_multiple_of(20) {
        living.heal(1.0);
        if food.saturation < 20.0 {
            food.saturation += 1.0;
        }
    }
    if age.is_multiple_of(10) && food.food < 20 {
        food.food += 1;
    }
}
