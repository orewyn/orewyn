//! A bee going into its hive and coming out of it.

use orewyn_shared::world::SavedEntity;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::{FULL, ROOM, WITH_NECTAR, WITHOUT, door};
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::Occupant;

impl State {
    /// Lets a bee out of the hive at `pos`. With `orderly`, it needs a free entrance and
    /// leaves its nectar as honey. Returns whether it is out.
    pub(super) fn free_bee(
        &mut self,
        world: &str,
        pos: Pos,
        bee: &Occupant,
        orderly: bool,
    ) -> bool {
        let facing = self.hive_facing(world, pos);
        let out = if orderly {
            let Some(facing) = facing.as_deref() else {
                return false;
            };
            let out = door(pos, facing);
            let blocked = self.chunks.get(world).is_none_or(|c| {
                let state = c.state(out);
                state.is_none_or(|s| c.traits(s).is_some_and(|t| t.full_cube))
            });
            if blocked {
                return false;
            }
            out
        } else {
            pos
        };
        let Some(format) = self.inventories.data.format.as_ref() else {
            return false;
        };
        let [x, y, z] = out.map(f64::from);
        let uuid = uuid::Uuid::from_u64_pair(
            self.tick.rotate_left(17) ^ crate::model::hash_bytes(&bee.bee),
            u64::from(bee.ticks) ^ u64::from_le_bytes(x.to_le_bytes()),
        );
        let at = [x + 0.5, y + 0.2, z + 0.5];
        let Some((saved, nectar)) = format.unstow_bee(&bee.bee, at, uuid.into_bytes()) else {
            tracing::warn!("a hive holds a bee that cannot be read");
            return false;
        };
        let delivers = orderly && nectar;
        if !self.let_out(world, saved, nectar && !delivers) {
            return false;
        }
        if delivers {
            self.add_honey(world, pos);
        }
        self.hive_sound(world, pos, "exit");
        true
    }

    fn let_out(&mut self, world: &str, saved: SavedEntity, nectar: bool) -> bool {
        let Ok(id) = self.revive_entity(world, None, saved) else {
            return false;
        };
        self.set_nectar(id, nectar);
        true
    }

    /// A bee brought its nectar: one level of honey, now and then two.
    fn add_honey(&mut self, world: &str, pos: Pos) {
        let level = self.honey(world, pos);
        if level >= FULL {
            return;
        }
        let two = level + 1 < FULL && self.tick.is_multiple_of(100);
        let level = level + if two { 2 } else { 1 };
        self.set_property(world, pos, "honey_level", &level.to_string());
        self.tell_comparators(world, pos);
    }

    /// Takes the bee `id` into the hive at `pos`, if it has room.
    pub(crate) fn enter_hive(&mut self, world: &str, pos: Pos, id: EntityId) {
        let mut inside = self.occupants(world, pos);
        if inside.len() >= ROOM || self.hive_facing(world, pos).is_none() {
            return;
        }
        // Its lead stays outside.
        self.release(id);
        let nectar = self.entities.all.get(&id).is_some_and(Entity::has_nectar);
        let Some((record, format)) = self.record(id).zip(self.inventories.data.format.as_ref())
        else {
            return;
        };
        let Some(bee) = format.stow_bee(&record, nectar) else {
            return;
        };
        inside.push(Occupant {
            bee,
            ticks: 0,
            min_ticks: if nectar { WITH_NECTAR } else { WITHOUT },
        });
        // As vanilla, which discards a bee that goes in.
        self.forget_scores(id);
        self.unload_with_riders(id);
        self.set_occupants(world, pos, &inside);
        self.hive_sound(world, pos, "enter");
    }

    /// Lets every bee out of a hive that broke, from the block entity `nbt` that went
    /// with it.
    pub(crate) fn empty_hive(&mut self, world: &str, pos: Pos) {
        let nbt = self.chunks.get(world).and_then(|c| c.broken_entity(pos));
        let format = self.inventories.data.format.as_ref();
        let Some(inside) = format.zip(nbt).map(|(f, nbt)| f.occupants(nbt)) else {
            return;
        };
        for bee in inside {
            self.free_bee(world, pos, &bee, false);
        }
    }
}
