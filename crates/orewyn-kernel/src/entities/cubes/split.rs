//! The split of a dying cube, as in vanilla 26.4.1: a slime or magma cube leaves 2 to 4 of half
//! its size, and a grown sulfur cube 2 young ones.
//!
//! `ponytail:` nothing primes a sulfur cube here, so none is refused its split. Upgrade path:
//! with the fuse, a primed one does not split.

use orewyn_shared::world::ticks::TickRandom;

use super::{Cube, SIZE, is_sulfur, shown_size};
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;
use crate::model::item::flag_nbt;
use orewyn_shared::world::mobs::Life;

const SALT: u64 = 0x0063_7562_6573;
/// The young ones that a grown sulfur cube leaves.
const SULFUR_HALVES: u32 = 2;

impl State {
    /// The body of a cube that is larger than the smallest goes: cubes of half its size take
    /// its place.
    pub(in crate::entities) fn split_cube(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let sulfur = is_sulfur(e);
        let size = shown_size(e);
        if !(sulfur || Cube::of(e).is_some()) || size <= 1 || e.owner.is_some() {
            return;
        }
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let (world, [x, y, z]) = (e.world().clone(), e.position);
        let (stays, no_ai) = (e.natural.is_none(), e.no_ai);
        let spread = f64::from(size) * 0.52 / 4.0;
        let mut random = TickRandom::new(&[SALT, self.tick, id.0]);
        let halves = if sulfur {
            SULFUR_HALVES
        } else {
            2 + random.next_below(3)
        };
        for n in 0..halves {
            let offset = |right: bool| if right { spread } else { -spread };
            let at = [x + offset(n % 2 == 1), y + 0.5, z + offset(n / 2 == 1)];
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
                child.halve(sulfur, size);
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

impl Entity {
    /// Gives a half the size that a cube of `size` leaves.
    fn halve(&mut self, sulfur: bool, size: u8) {
        // A half of a sulfur cube is young, which gives it its size.
        if sulfur {
            self.grown_to(Life::newborn());
        } else {
            let half = i32::from(size / 2);
            self.describe(vec![(SIZE, MetadataValue::Int(half))]);
        }
    }
}
