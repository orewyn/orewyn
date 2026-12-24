//! What the mobs of a mansion's data markers draw from the random source of the region. The
//! plants decorated later in the chunk, such as pale moss carpets, draw from the same source,
//! so the draws are made although generation does not spawn the mobs yet.

use crate::vanilla::worldgen::random::RandomSource;

/// A data marker that spawns mobs.
#[derive(Clone, Copy)]
pub(super) enum Marker {
    Evoker,
    Vindicator,
    Allays,
}

impl Marker {
    pub(super) fn named(name: &str) -> Option<Self> {
        match name {
            "Mage" => Some(Self::Evoker),
            "Warrior" => Some(Self::Vindicator),
            "Group of Allays" => Some(Self::Allays),
            _ => None,
        }
    }

    /// Draws what `finalizeSpawn` of the marker's mobs draws, in vanilla's order.
    pub(super) fn draw(self, random: &mut impl RandomSource) {
        match self {
            Self::Evoker => spawn(random),
            Self::Vindicator => {
                spawn(random);
                // The chance to enchant the axe, which no new world is hard enough to pass.
                random.next_float();
            }
            Self::Allays => {
                for _ in 0..=random.next_int_bounded(3) {
                    spawn(random);
                }
            }
        }
    }
}

/// `Mob.finalizeSpawn`: the follow range bonus, a triangle distribution of two doubles, and
/// whether the mob is left-handed.
fn spawn(random: &mut impl RandomSource) {
    random.next_double();
    random.next_double();
    random.next_float();
}

#[cfg(test)]
mod tests {
    use super::Marker;
    use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

    /// Whether drawing for `marker` moves the source as far as `doubles` doubles and `floats`
    /// floats do.
    fn draws(marker: Marker, doubles: u32, floats: u32) -> bool {
        let (mut drawn, mut expected) = (LegacyRandom::new(1), LegacyRandom::new(1));
        marker.draw(&mut drawn);
        for _ in 0..doubles {
            expected.next_double();
        }
        for _ in 0..floats {
            expected.next_float();
        }
        drawn.next_long() == expected.next_long()
    }

    #[test]
    fn each_mob_draws_what_its_spawn_does() {
        assert!(draws(Marker::Evoker, 2, 1));
        assert!(draws(Marker::Vindicator, 2, 2));
    }
}
