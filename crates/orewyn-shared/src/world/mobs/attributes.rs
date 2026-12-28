//! The values that one mob has of its own, which its provider gives it
//! ([ADR-0750](../../../../../docs/adr/ADR-0750-each-mob-has-the-attributes-that-its-provider-gives-it.md)).

use alloc::vec::Vec;

use super::mount::MOST_COLUMNS;
use crate::world::db::Wire;

/// The fastest `movement_speed` or `jump_strength`.
pub(super) const FASTEST: f64 = 2.0;
/// The most `max_health` that vanilla's attribute takes.
const HEALTHIEST: f32 = 1_024.0;

/// What one mob has of its own, in place of what its type has.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MobAttributes {
    /// Its `movement_speed`.
    pub speed: f64,
    /// Its `jump_strength`, in blocks a tick.
    pub jump: f64,
    /// Its `max_health`.
    pub health: f32,
    /// The columns of 3 slots of its chest, as the strength of a vanilla llama. 0 takes
    /// those of its type's [`Mount::chest`](super::Mount::chest).
    pub strength: u8,
}

impl MobAttributes {
    /// Whether every value is one that the core takes.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        (0.0..=FASTEST).contains(&self.speed)
            && (0.0..=FASTEST).contains(&self.jump)
            && self.health > 0.0
            && self.health <= HEALTHIEST
            && self.strength <= MOST_COLUMNS
    }
}

impl Wire for MobAttributes {
    fn put(&self, out: &mut Vec<u8>) {
        self.speed.put(out);
        self.jump.put(out);
        self.health.put(out);
        self.strength.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            speed: Wire::take(input)?,
            jump: Wire::take(input)?,
            health: Wire::take(input)?,
            strength: Wire::take(input)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_that_no_mob_has_are_not_valid() {
        let good = MobAttributes {
            speed: 0.2,
            jump: 0.7,
            health: 30.0,
            strength: 3,
        };
        assert!(good.is_valid());
        for bad in [
            MobAttributes {
                speed: -0.1,
                ..good
            },
            MobAttributes {
                jump: f64::NAN,
                ..good
            },
            MobAttributes {
                health: 0.0,
                ..good
            },
            MobAttributes {
                health: f32::INFINITY,
                ..good
            },
            MobAttributes {
                strength: 6,
                ..good
            },
        ] {
            assert!(!bad.is_valid(), "{bad:?}");
        }
    }
}
