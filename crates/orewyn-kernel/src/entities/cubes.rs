//! Slimes and magma cubes, whose size gives their box, health, damage and drops, as in vanilla
//! 26.4.1. A dying one that is not the smallest splits. The size of a sulfur cube gives its box
//! and health: 1 while it is young and 2 once it is grown.
//!
//! `ponytail:` a plugin's cube keeps what its plugin gives it and does not split.
//! Upgrade path: an event of the split for plugins.

mod split;

use super::wounds::HEALTH;
use super::{Entity, camel, walker};
use crate::model::MetadataValue;

/// The metadata index of the size.
pub(crate) const SIZE: u8 = 18;
/// The metadata index of how puffed up a pufferfish is.
const PUFF_STATE: u8 = 17;
/// The jump strength of the smallest magma cube, and what each size adds.
const MAGMA_JUMP: f32 = 0.42;
const MAGMA_JUMP_PER_SIZE: f32 = 0.1;
/// The health of a sulfur cube for each of its size.
const SULFUR_HEALTH: f32 = 4.0;

/// What the size of a slime or magma cube gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cube {
    pub size: u8,
    pub magma: bool,
}

impl Cube {
    /// What `e` is, if it is a slime or magma cube.
    pub(crate) fn of(e: &Entity) -> Option<Self> {
        let magma = match e.kind.info()?.name {
            "slime" => false,
            "magma_cube" => true,
            _ => return None,
        };
        Some(Self {
            size: shown_size(e),
            magma,
        })
    }

    pub(crate) fn health(self) -> f32 {
        f32::from(self.size) * f32::from(self.size)
    }

    /// The damage of its touch: the smallest slime does none.
    pub(crate) fn damage(self) -> f32 {
        match (self.magma, self.size) {
            (true, size) => f32::from(size) + 2.0,
            (false, 1) => 0.0,
            (false, size) => f32::from(size),
        }
    }

    pub(crate) fn armor(self) -> f64 {
        if self.magma {
            f64::from(self.size) * 3.0
        } else {
            0.0
        }
    }
}

impl Entity {
    /// The health that its size gives it, if it is a cube of any kind, else `of_type`.
    pub(crate) fn health_of_size(&self, of_type: f32) -> f32 {
        match Cube::of(self) {
            Some(cube) => cube.health(),
            None if is_sulfur(self) => SULFUR_HEALTH * f32::from(shown_size(self)),
            None => of_type,
        }
    }
}

/// The size that clients are shown of a cube.
fn shown_size(e: &Entity) -> u8 {
    let shown = e.metadata.iter().find_map(|(index, value)| match value {
        MetadataValue::Int(size) if *index == SIZE => u8::try_from(*size).ok(),
        _ => None,
    });
    shown.unwrap_or(1).max(1)
}

fn is_sulfur(e: &Entity) -> bool {
    e.kind.info().is_some_and(|k| k.name == "sulfur_cube")
}

/// How many times the box of the smallest pufferfish this one's is, and 1 for any other.
fn puffed(e: &Entity) -> f32 {
    if e.kind.info().is_none_or(|k| k.name != "pufferfish") {
        return 1.0;
    }
    let puffed = e.metadata.iter().find_map(|(index, value)| match value {
        MetadataValue::Int(state) if *index == PUFF_STATE => Some(*state),
        _ => None,
    });
    match puffed {
        Some(1) => 1.4,
        Some(2) => 2.0,
        _ => 1.0,
    }
}

impl Entity {
    /// Whether the value at `index` changes the size of its box.
    pub(super) fn sizes_body(&self, index: u8) -> bool {
        match self.kind.info().map(|k| k.name) {
            Some("pufferfish") => index == PUFF_STATE,
            Some("sulfur_cube") => index == SIZE,
            _ => index == SIZE && Cube::of(self).is_some() || camel::sizes_body(self, index),
        }
    }

    /// Gives a sulfur cube the size `size` and all the health of it; any other entity is left
    /// as it is.
    pub(super) fn size_sulfur_cube(&mut self, size: i32) {
        if !is_sulfur(self) {
            return;
        }
        self.describe(vec![(SIZE, MetadataValue::Int(size))]);
        // A hurt one heals, which its viewers are told.
        if self.wounds.health.take().is_some() {
            let health = self.health_of_size(0.0);
            self.describe(vec![(HEALTH, MetadataValue::Float(health))]);
        }
    }

    /// How many times the box of its type its size or puff makes this one's.
    pub(crate) fn scale(&self) -> f32 {
        match Cube::of(self) {
            Some(cube) => f32::from(cube.size),
            None if is_sulfur(self) => f32::from(shown_size(self)),
            None => puffed(self),
        }
    }

    /// Gives the body of a walker the size that it has now.
    pub(super) fn fit_body(&mut self) {
        let adult = self.kind.info().and_then(|k| walker(k.name, self.position));
        let (size, cube) = (self.size_now(), Cube::of(self));
        if let (Some(body), Some(adult), Some((width, height, eyes))) =
            (&mut self.living, adult, size)
        {
            body.build = adult.build;
            body.build.width = width;
            body.build.heights = [height; 3];
            body.build.eyes = [eyes; 3];
            if let Some(cube) = cube.filter(|c| c.magma) {
                body.build.jump = MAGMA_JUMP + MAGMA_JUMP_PER_SIZE * f32::from(cube.size);
            }
        }
        self.heed_build();
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::kernel::entity_tracking::EntityKind;

    #[test]
    fn the_size_gives_health_damage_and_armour() {
        let cube = |size, magma| Cube { size, magma };
        assert_eq!(cube(4, false).health().to_bits(), 16.0_f32.to_bits());
        assert_eq!(cube(1, false).damage().to_bits(), 0.0_f32.to_bits());
        assert_eq!(cube(2, false).damage().to_bits(), 2.0_f32.to_bits());
        assert_eq!(cube(1, true).damage().to_bits(), 3.0_f32.to_bits());
        assert_eq!(cube(4, true).armor().to_bits(), 12.0_f64.to_bits());
        assert_eq!(cube(4, false).armor().to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn a_grown_sulfur_cube_is_twice_as_big_as_a_young_one() {
        let kind = EntityKind::by_name("sulfur_cube").unwrap_or(EntityKind(u16::MAX));
        let mut cube = Entity::new("world".to_owned(), Uuid::nil(), kind, [0.0; 3]);
        for (size, side) in [(1, 0.49_f32), (2, 0.98)] {
            cube.describe(vec![(SIZE, MetadataValue::Int(size))]);
            let width = cube.size_now().map(|(width, ..)| width.to_bits());
            assert_eq!(width, Some(side.to_bits()));
        }
    }

    #[test]
    fn the_box_of_a_pufferfish_grows_as_it_puffs_up() {
        let kind = EntityKind::by_name("pufferfish").unwrap_or(EntityKind(u16::MAX));
        let mut fish = Entity::new("world".to_owned(), Uuid::nil(), kind, [0.0; 3]);
        for (state, scale) in [(0, 1.0_f32), (1, 1.4), (2, 2.0)] {
            fish.describe(vec![(PUFF_STATE, MetadataValue::Int(state))]);
            assert_eq!(fish.scale().to_bits(), scale.to_bits());
        }
    }
}
