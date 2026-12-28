//! A bee going into its hive and coming out of it.

use orewyn_shared::world::SavedEntity;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use uuid::Uuid;

use super::{FULL, PLUGIN_ROOM, ROOM, WITH_NECTAR, WITHOUT, door};
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::Occupant;
use orewyn_contracts::Part;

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
        let [x, y, z] = out.map(f64::from);
        let Some(nectar) = self.revive_bee(world, bee, [x + 0.5, y + 0.2, z + 0.5], !orderly)
        else {
            return false;
        };
        if orderly && nectar {
            self.add_honey(world, pos);
        }
        self.hive_sound(world, pos, "exit");
        true
    }

    /// Brings the bee back at `at`, with its nectar if it `keeps` it. Returns whether it
    /// went in with nectar; `None` when it did not come back.
    fn revive_bee(
        &mut self,
        world: &str,
        bee: &Occupant,
        at: [f64; 3],
        keeps: bool,
    ) -> Option<bool> {
        let format = self.inventories.data.format.as_ref()?;
        let uuid = Uuid::from_u64_pair(
            self.tick.rotate_left(17) ^ crate::model::hash_bytes(&bee.bee),
            u64::from(bee.ticks) ^ u64::from_le_bytes(at[0].to_le_bytes()),
        );
        let Some((saved, nectar)) = format.unstow_bee(&bee.bee, at, uuid.into_bytes()) else {
            tracing::warn!("a hive holds a bee that cannot be read");
            return None;
        };
        self.let_out(world, saved, nectar && keeps)
            .then_some(nectar)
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

    /// Takes the bee `id` into the hive at `pos`, if it has room, unless
    /// `vanilla:hives` is off.
    pub(crate) fn enter_hive(&mut self, world: &str, pos: Pos, id: EntityId) {
        if !self.cfg.parts.on(Part::Hives) {
            return;
        }
        let nectar = self.entities.all.get(&id).is_some_and(Entity::has_nectar);
        let min_ticks = if nectar { WITH_NECTAR } else { WITHOUT };
        self.stow_bee(world, pos, id, min_ticks, ROOM);
    }

    /// A plugin takes the living entity with `uuid` into the hive at `pos`. Nothing
    /// happens to one that carries another.
    pub(crate) fn plugin_enter_hive(&mut self, world: &str, pos: Pos, uuid: Uuid, min_ticks: u32) {
        let Some(id) = self.any_by_uuid(uuid) else {
            return;
        };
        let free = self.entities.all.get(&id);
        if free.is_some_and(|e| e.world() == world && e.riders.is_empty()) && self.is_living(id) {
            self.stow_bee(world, pos, id, min_ticks, PLUGIN_ROOM);
        }
    }

    /// A plugin lets the bee at `index` of the hive at `pos` out at `at`. With
    /// `delivered`, it comes out without its nectar.
    pub(crate) fn plugin_leave_hive(
        &mut self,
        world: &str,
        pos: Pos,
        index: usize,
        at: [f64; 3],
        delivered: bool,
    ) {
        let mut inside = self.occupants(world, pos);
        if self.hive_facing(world, pos).is_none() {
            return;
        }
        let Some(bee) = inside.get(index) else {
            return;
        };
        let bee = bee.clone();
        if self.revive_bee(world, &bee, at, !delivered).is_none() {
            return;
        }
        inside.remove(index);
        self.set_occupants(world, pos, &inside);
        self.hive_sound(world, pos, "exit");
    }

    fn stow_bee(&mut self, world: &str, pos: Pos, id: EntityId, min_ticks: u32, room: usize) {
        let mut inside = self.occupants(world, pos);
        if inside.len() >= room || self.hive_facing(world, pos).is_none() {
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
            min_ticks,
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
