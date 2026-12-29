//! The mind of a mob that goes through the air in its own way. While a player holds a compass it
//! goes south: a ghast, a happy ghast and a phantom up to y 68 on the way, a vex level and
//! through whatever stands there, a blaze up where it is, a breeze in long jumps and the Wither
//! up to y 68, blue as at its start. Otherwise nothing drives it. The blaze and the breeze push
//! off with a velocity, as their minds do in vanilla.

use alloc::string::{String, ToString};

use orewyn::chunks::mobs::{Jet, MobAction, MobLooks, MobMind, MobSenses, MobWorld};
use orewyn::chunks::physics::Drive;

#[derive(Debug)]
pub struct Aviator {
    kind: String,
}

impl Aviator {
    /// The mind of a mob of the type, or `None` for a type that does not fly this way.
    pub fn new(kind: &str) -> Option<Self> {
        let flies = matches!(
            kind,
            "ghast" | "happy_ghast" | "phantom" | "vex" | "blaze" | "breeze" | "wither"
        );
        flies.then(|| Self {
            kind: kind.to_string(),
        })
    }

    /// What it does while a player holds a compass.
    fn flight(&self, [_, y, z]: [f64; 3]) -> Drive {
        // How much of the air speed of its type it asks for, so that all stay in view.
        let share = match self.kind.as_str() {
            "phantom" => 0.1,
            "happy_ghast" => 0.25,
            _ => 1.0,
        };
        let below = y < 68.0;
        let south = Drive {
            ahead: if z < 12.0 { share } else { 0.0 },
            flight: Some(if below { share } else { 0.0 }),
            ..Drive::HOVER
        };
        match self.kind.as_str() {
            "vex" => Drive {
                flight: Some(0.0),
                ..south
            },
            "blaze" | "breeze" => Drive::default(),
            _ => south,
        }
    }
}

impl Aviator {
    /// The velocity that a blaze rises with, and that a breeze leaps with from the ground.
    fn push(&self, senses: &MobSenses<'_>) -> Option<[f64; 3]> {
        let [x, y, z] = senses.velocity;
        let [_, high, south] = senses.feet;
        match self.kind.as_str() {
            "blaze" if high < 68.0 => Some([x, y + (0.3 - y) * 0.3, z]),
            "breeze" if south < 8.0 && y.abs() < 0.1 => Some([0.0, 0.8, 0.4]),
            _ => None,
        }
    }
}

impl MobMind for Aviator {
    fn tick(&mut self, senses: MobSenses<'_>, _world: &mut dyn MobWorld) -> MobAction {
        let compass = Some("minecraft:compass");
        let driven = (senses.players.iter()).any(|p| p.held[0].as_deref() == compass);
        let mut action = MobAction::facing(0.0);
        if driven {
            action.drive = self.flight(senses.feet);
            action.jet = self.push(&senses).map(Jet::Push);
            if self.kind == "wither" {
                action.looks = MobLooks::default().number("invulnerable", 110);
            }
        }
        action
    }
}
