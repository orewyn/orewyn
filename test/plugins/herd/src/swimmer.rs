//! The guardians, turtles, frogs, tadpoles and nautiluses of `test:herd`. Each floats in water
//! and lies on land. While a player holds a compass it goes south, and while a player holds a
//! stick of bamboo a guardian points its beam at them and a frog its tongue.

use orewyn::chunks::mobs::{MobAction, MobMind, MobSenses, MobTarget, MobWorld};
use orewyn::chunks::physics::Drive;

use crate::floor;

/// The walking speed and input of its drive.
const PACE: f32 = 0.2;
/// The input of a tadpole: it swims as a fish, which a unit of input pushes a tenth as hard as
/// it does a guardian or a turtle. At [`PACE`] it takes about as long as a test waits.
const FISH_INPUT: f32 = 1.0;

#[derive(Debug)]
pub struct Swimmer {
    /// It sinks unless its drive holds it up, as a guardian, a turtle and a tadpole do.
    sinks: bool,
    /// The input that takes it forward.
    ahead: f32,
}

impl Swimmer {
    pub fn new(kind: &str) -> Option<Self> {
        let sinks = match kind {
            "guardian" | "elder_guardian" | "turtle" | "tadpole" => true,
            "frog" | "nautilus" | "zombie_nautilus" => false,
            _ => return None,
        };
        let ahead = if kind == "tadpole" { FISH_INPUT } else { PACE };
        Some(Self { sinks, ahead })
    }
}

impl MobMind for Swimmer {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let held = |item| {
            let item = Some(item);
            senses.players.iter().find(|p| p.held[0].as_deref() == item)
        };
        let [x, y, z] = senses.feet;
        let wet = world.water([floor(x), floor(y), floor(z)]);
        let pace = if held("minecraft:compass").is_some() {
            // On land it flops, and dries out where it is.
            if wet { self.ahead } else { PACE }
        } else {
            0.0
        };
        let float = match (wet, self.sinks) {
            (false, _) => Drive::default(),
            (true, true) => Drive::AFLOAT,
            (true, false) => Drive::HOVER,
        };
        MobAction {
            drive: Drive {
                ahead: pace,
                speed: PACE,
                ..float
            },
            aims: held("minecraft:bamboo")
                .map_or(MobTarget::Nobody, |p| MobTarget::Entity(p.id)),
            ..MobAction::facing(0.0)
        }
    }
}
