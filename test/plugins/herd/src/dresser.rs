//! The mind of a mob whose looks the tests change. It stands, and while a player holds a
//! feather it dresses as its type says. A pig asks for a variant that only wolves have.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};

#[derive(Debug)]
pub struct Dresser {
    looks: MobLooks,
}

impl Dresser {
    /// The mind of a mob of the type, or `None` for a type that is not dressed.
    pub fn new(kind: &str) -> Option<Self> {
        let looks = MobLooks::default();
        let looks = match kind {
            "cat" => looks
                .name("variant", "siamese")
                .name("collar_color", "blue")
                .flag("tamed", true)
                .flag("sitting", true),
            "creeper" => looks.flag("charged", true),
            "fox" => looks.name("pose", "sleeping"),
            "pig" => looks.name("variant", "ashen"),
            _ => return None,
        };
        Some(Self { looks })
    }
}

impl MobMind for Dresser {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let feather = Some("minecraft:feather");
        let asked = senses
            .players
            .iter()
            .any(|p| p.held[0].as_deref() == feather);
        let mut action = MobAction::facing(senses.yaw);
        if asked {
            action.looks = self.looks.clone();
        }
        action
    }
}
