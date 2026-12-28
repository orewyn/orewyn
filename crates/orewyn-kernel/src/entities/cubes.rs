//! Slimes and magma cubes, whose size gives their box, health, damage and drops, as in vanilla
//! 26.4.1. A dying one that is not the smallest splits.
//!
//! `ponytail:` a plugin's cube keeps what its plugin gives it and does not split.
//! Upgrade path: an event of the split for plugins.

use orewyn_shared::world::ticks::TickRandom;

use super::{Entity, walker};
use crate::kernel::combat::Surroundings;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;
use crate::model::item::flag_nbt;

/// The metadata index of the size.
pub(crate) const SIZE: u8 = 18;
/// The metadata index of how puffed up a pufferfish is.
const PUFF_STATE: u8 = 17;
/// The jump strength of the smallest magma cube, and what each size adds.
const MAGMA_JUMP: f32 = 0.42;
const MAGMA_JUMP_PER_SIZE: f32 = 0.1;
const SALT: u64 = 0x0063_7562_6573;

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
        let shown = e.metadata.iter().find_map(|(index, value)| match value {
            MetadataValue::Int(size) if *index == SIZE => u8::try_from(*size).ok(),
            _ => None,
        });
        Some(Self {
            size: shown.unwrap_or(1).max(1),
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
            _ => index == SIZE && Cube::of(self).is_some(),
        }
    }

    /// How many times the box of its type this one's is.
    pub(crate) fn scale(&self) -> f32 {
        match Cube::of(self) {
            Some(cube) => f32::from(cube.size),
            None if self.life.is_baby() => 0.5,
            None => puffed(self),
        }
    }

    /// Gives the body of a walker the size that it has now.
    pub(super) fn fit_body(&mut self) {
        let adult = self.kind.info().and_then(|k| walker(k.name, self.position));
        let (scale, cube) = (self.scale(), Cube::of(self));
        if let (Some(body), Some(adult)) = (&mut self.living, adult) {
            body.build = adult.build;
            body.build.width *= scale;
            body.build.heights = body.build.heights.map(|h| h * scale);
            body.build.eyes = body.build.eyes.map(|h| h * scale);
            if let Some(cube) = cube.filter(|c| c.magma) {
                body.build.jump = MAGMA_JUMP + MAGMA_JUMP_PER_SIZE * f32::from(cube.size);
            }
        }
    }
}

impl State {
    /// A magma cube takes no harm from what burns in its surroundings.
    pub(super) fn shield_cube(&self, id: EntityId, at: &mut Surroundings) {
        let cube = self.entities.all.get(&id).and_then(Cube::of);
        if cube.is_some_and(|c| c.magma) {
            (at.lava, at.magma, at.fire, at.campfire) = (false, false, None, None);
        }
    }

    /// The body of a slime or magma cube that is larger than the smallest goes: 2 to 4 of
    /// half its size take its place.
    pub(super) fn split_cube(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let Some(cube) = Cube::of(e).filter(|c| c.size > 1 && e.owner.is_none()) else {
            return;
        };
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let (world, [x, y, z]) = (e.world().clone(), e.position);
        let (stays, no_ai) = (e.natural.is_none(), e.no_ai);
        let spread = f64::from(cube.size) * 0.52 / 4.0;
        let mut random = TickRandom::new(&[SALT, self.tick, id.0]);
        for n in 0..2 + random.next_below(3) {
            let side = |right: bool| if right { spread } else { -spread };
            let at = [x + side(n % 2 == 1), y + 0.5, z + side(n / 2 == 1)];
            let yaw = f32::from(u16::try_from(random.next_below(360)).unwrap_or_default());
            let name = self.entities.all.get(&id).map(Entity::name_taken);
            let Some(child) = self.egg_mob(&world, kind, at, yaw) else {
                return;
            };
            // As vanilla, the halves of one with `NoAI` have it too.
            if no_ai {
                self.wear(child, kind, flag_nbt("NoAI"));
            }
            if let Some(child) = self.entities.all.get_mut(&child) {
                let half = i32::from(cube.size / 2);
                child.describe(vec![(SIZE, MetadataValue::Int(half))]);
                if let Some(name) = name {
                    child.take_name(name);
                }
                if stays {
                    child.natural = None;
                }
            }
        }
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
    fn the_box_of_a_pufferfish_grows_as_it_puffs_up() {
        let kind = EntityKind::by_name("pufferfish").unwrap_or(EntityKind(u16::MAX));
        let mut fish = Entity::new("world".to_owned(), Uuid::nil(), kind, [0.0; 3]);
        for (state, scale) in [(0, 1.0_f32), (1, 1.4), (2, 2.0)] {
            fish.describe(vec![(PUFF_STATE, MetadataValue::Int(state))]);
            assert_eq!(fish.scale().to_bits(), scale.to_bits());
        }
    }
}
