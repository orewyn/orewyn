//! What the kernel does for zombies: the babies and door breakers among new ones, what `summon`
//! says of them, and the doors that they break, as in vanilla 26.4.1.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::game_rules::MOB_GRIEFING;
use orewyn_shared::world::mobs::{DOOR_BREAKS_IN, DoorStrike, Life};
use orewyn_shared::world::ticks::TickRandom;

use super::Entity;
use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// The chance that a new zombie is a baby, in a thousand.
const BABY: u32 = 50;
/// The chance that a new zombie of a hard world breaks doors, in a thousand.
///
/// `ponytail:` vanilla's lowest local difficulty of a hard world, everywhere. Upgrade path:
/// issue 1325.
const BREAKER: u32 = 12;
/// A baby that no tick of its life grows up.
pub(super) const FOR_GOOD: Life = Life {
    age: i32::MIN,
    love: 0,
};
/// The ticks between two knocks.
const KNOCK: u32 = 20;

/// The doors that mobs are breaking, each with how far it is gone, from 0 to 9.
pub(crate) type Doors = BTreeMap<EntityId, (Pos, u8)>;

impl Entity {
    fn is_zombie(&self) -> bool {
        self.kind.info().is_some_and(|k| k.name == "zombie")
    }

    /// Makes a zombie that is new to the world a baby or a door breaker now and then.
    pub(super) fn new_zombie(&mut self, random: &mut TickRandom, hard: bool) {
        if !self.is_zombie() {
            return;
        }
        if random.next_below(1000) < BABY {
            self.grown_to(FOR_GOOD);
        }
        self.breaks_doors = hard && random.next_below(1000) < BREAKER;
    }
}

impl State {
    /// Gives a zombie that was summoned with data what `IsBaby` and `CanBreakDoors` say.
    pub(crate) fn set_zombie(&mut self, id: EntityId, baby: bool, breaks_doors: bool) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.grown_to(if baby { FOR_GOOD } else { Life::default() });
            e.breaks_doors = breaks_doors;
        }
    }

    /// One tick of a mob at a door: its cracks, its knocks and, at the last, its end.
    pub(super) fn strike_door(&mut self, id: EntityId, DoorStrike { at, ticks }: DoorStrike) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (world, position) = (e.world().clone(), e.position);
        // While mobs may not grief the door gets no cracks and no knocks, and stays.
        if ticks == 0 || !self.rules_of(&world).bool(MOB_GRIEFING) {
            self.entities.doors.remove(&id);
            return;
        }
        if ticks >= DOOR_BREAKS_IN {
            self.entities.doors.remove(&id);
        } else {
            let stage = u8::try_from(ticks * 10 / DOOR_BREAKS_IN).unwrap_or(9);
            self.entities.doors.insert(id, (at.into(), stage));
        }
        let hostile = SoundCategory::Hostile;
        if ticks >= DOOR_BREAKS_IN {
            let sound = "entity.zombie.break_wooden_door";
            self.sound_near(&world, position, sound, hostile, (1.0, 1.0));
            let Some(chunks) = self.chunks.get_mut(&world) else {
                return;
            };
            if chunks.state(at.into()).is_some() {
                let changed = self.blocks.changed.entry(world).or_default();
                Editor::new(chunks, changed).remove_broken(at.into());
            }
        } else if ticks % KNOCK == 1 {
            let sound = "entity.zombie.attack_wooden_door";
            self.sound_near(&world, position, sound, hostile, (1.0, 1.0));
        }
    }

    /// Forgets the doors of those that are gone or dead.
    pub(super) fn drop_lost_doors(&mut self) {
        let all = &self.entities.all;
        let breaking = |id: &EntityId| all.get(id).is_some_and(|e| !e.wounds.is_dying());
        self.entities.doors.retain(|id, _| breaking(id));
    }
}
