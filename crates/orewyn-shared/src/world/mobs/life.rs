//! The age and love of an animal, as `AgeableMob` and `Animal` of 26.4.1: a baby counts up
//! to 0, and a parent counts down to 0 from its cooldown.

/// The age of a new baby: it is grown 20 minutes later.
const BABY: i32 = -24_000;
/// The ticks before a parent breeds again.
const COOLDOWN: i32 = 6_000;
/// The ticks that an animal stays in love after its food.
const LOVE: u16 = 600;

/// What an animal keeps of its age and its love.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Life {
    /// Below 0 a baby, above 0 a parent that rests.
    pub age: i32,
    /// The ticks for which it is still in love.
    pub love: u16,
}

impl Life {
    /// The life of a newborn.
    #[must_use]
    pub const fn newborn() -> Self {
        Self { age: BABY, love: 0 }
    }

    /// Whether it is a baby.
    #[must_use]
    pub const fn is_baby(self) -> bool {
        self.age < 0
    }

    /// Takes a piece of food: a grown animal falls in love, and a baby takes a tenth off the
    /// whole seconds that it has left to grow. Returns whether it took it.
    pub const fn feed(&mut self) -> bool {
        if self.age == 0 && self.love == 0 {
            self.love = LOVE;
        } else if self.is_baby() {
            self.age += -self.age / 20 / 10 * 20;
        } else {
            return false;
        }
        true
    }

    /// Takes whole seconds off the time that a baby has left to grow; one that has no more
    /// left grows up in the next tick.
    pub const fn age_up(&mut self, seconds: i32) {
        if self.is_baby() {
            let age = self.age.saturating_add(seconds.saturating_mul(20));
            self.age = if age < 0 { age } else { -1 };
        }
    }

    /// It had a baby: it rests.
    pub const fn bred(&mut self) {
        (self.age, self.love) = (COOLDOWN, 0);
    }

    /// One tick. Returns whether a baby grew up in it.
    pub const fn tick(&mut self) -> bool {
        self.love = self.love.saturating_sub(1);
        let was_baby = self.is_baby();
        self.age -= self.age.signum();
        was_baby && !self.is_baby()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grown_animal_takes_food_once_until_it_has_rested() {
        let mut life = Life::default();
        assert!(life.feed());
        assert_eq!(life.love, LOVE);
        assert!(!life.feed());
        life.bred();
        assert!(!life.feed());
        for _ in 0..COOLDOWN {
            assert!(!life.tick());
        }
        assert!(life.feed());
    }

    #[test]
    fn a_minute_off_a_baby_that_is_nearly_grown_grows_it_up() {
        let mut life = Life { age: -100, love: 0 };
        life.age_up(60);
        assert!(life.tick());
        life.age_up(60);
        assert_eq!(life.age, 0);
    }

    #[test]
    fn a_baby_grows_in_time_and_faster_with_food() {
        let mut life = Life::newborn();
        assert!(life.feed());
        assert_eq!(life.age, BABY + 2_400);
        let ticks = -life.age;
        for _ in 1..ticks {
            assert!(!life.tick());
        }
        assert!(life.tick());
        assert_eq!(life.age, 0);
    }
}
