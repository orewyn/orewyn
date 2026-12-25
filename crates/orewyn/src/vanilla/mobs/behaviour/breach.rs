//! Breaking down a wooden door that stands in the way, as `BreakDoorGoal` of 26.4.1. How far
//! the door is gone is the count of the ticks; the kernel shows it and takes the door away.

use orewyn_shared::ai::block_of;
use orewyn_shared::world::mobs::{DOOR_BREAKS_IN, DoorStrike, MobSenses, MobWorld};

/// How far ahead of its feet it finds a door in its way.
const AHEAD: f64 = 0.6;
/// The square of how far it may be pushed from the door and still hit it.
const NEAR: f64 = 4.0;

/// The door that a mob works at.
#[derive(Debug, Default)]
pub(super) struct Breach {
    door: Option<[i32; 3]>,
    ticks: u32,
}

impl Breach {
    /// One tick of a mob that faces `yaw` and, with `walks`, walks that way.
    pub(super) fn tick(
        &mut self,
        senses: &MobSenses<'_>,
        world: &dyn MobWorld,
        yaw: f32,
        walks: bool,
    ) -> Option<DoorStrike> {
        let feet = senses.feet;
        let near = |[x, _, z]: [i32; 3]| {
            let (dx, dz) = (f64::from(x) + 0.5 - feet[0], f64::from(z) + 0.5 - feet[2]);
            dx * dx + dz * dz <= NEAR
        };
        if let Some(at) = self.door {
            if senses.breaks_doors && near(at) && world.wooden_door(at) {
                self.ticks += 1;
                let ticks = self.ticks;
                if ticks >= DOOR_BREAKS_IN {
                    *self = Self::default();
                }
                return Some(DoorStrike { at, ticks });
            }
            *self = Self::default();
            return Some(DoorStrike { at, ticks: 0 });
        }
        if !walks || !senses.breaks_doors {
            return None;
        }
        let turn = f64::from(yaw).to_radians();
        let ahead = [
            feet[0] - turn.sin() * AHEAD,
            feet[1],
            feet[2] + turn.cos() * AHEAD,
        ];
        self.door = Some(block_of(ahead)).filter(|&at| world.wooden_door(at));
        None
    }
}
