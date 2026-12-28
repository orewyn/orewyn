//! The mind of a fox. It stands, and the item in the first player's hand says what it does: a
//! feather, sleep; an item of [`POSES`], take that pose; a bowl, use up one of what it holds,
//! once each time the player takes the bowl into their hand.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};

/// The pose that each item asks for.
const POSES: [(&str, &str); 4] = [
    ("minecraft:stick", "crouching"),
    ("minecraft:apple", "interested"),
    ("minecraft:slime_ball", "pouncing"),
    ("minecraft:snowball", "faceplanted"),
];

#[derive(Debug, Default)]
pub struct Fox {
    bowl_seen: bool,
}

impl MobMind for Fox {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let held = senses.players.first().and_then(|p| p.held[0].as_deref());
        let mut action = MobAction::facing(senses.yaw);
        if held == Some("minecraft:feather") {
            action.looks = MobLooks::default().name("pose", "sleeping");
        } else if POSES.iter().any(|(item, _)| held == Some(item)) {
            for (item, pose) in POSES {
                action.looks = action.looks.flag(pose, held == Some(item));
            }
        }
        let bowl = held == Some("minecraft:bowl");
        action.consumes = bowl && !self.bowl_seen;
        self.bowl_seen = bowl;
        action
    }
}
