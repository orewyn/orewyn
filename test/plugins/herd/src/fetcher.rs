//! The allay of `test:herd`: it takes what a player hands it and gives it back to an empty
//! hand, and goes to more of what it holds. An amethyst shard makes another allay. It
//! dances while a jukebox plays, and goes to the top of a note block that plays.

use alloc::vec::Vec;

use orewyn::chunks::mobs::{
    ClickAnswer, EMPTY_HAND, MobAction, MobLooks, MobMind, MobSenses, MobWorld,
};
use orewyn::chunks::{BlockPos, Vec3};

/// What the allay keeps from tick to tick.
#[derive(Debug, Default)]
pub struct Fetcher {
    dancing: bool,
}

impl MobMind for Fetcher {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let mut action = MobAction::facing(senses.yaw);
        action.answer = senses.clicked.and_then(|click| match click.item.as_str() {
            EMPTY_HAND => Some(ClickAnswer::Take),
            "minecraft:amethyst_shard" if !senses.resting => {
                action.duplicate = true;
                Some(ClickAnswer::Use)
            }
            _ => Some(ClickAnswer::Give),
        });
        let held = senses.held.map(|h| h.item.clone());
        action.wants = Some(held.into_iter().collect::<Vec<_>>());
        if senses.jukebox.is_some() != self.dancing {
            self.dancing = !self.dancing;
            action.looks = MobLooks::default().flag("dancing", self.dancing);
        }
        let note = senses.note.map(|BlockPos { x, y, z }| {
            Vec3::new(f64::from(x) + 0.5, f64::from(y + 1), f64::from(z) + 0.5)
        });
        action.teleport = note.or_else(|| senses.items.first().map(|item| item.feet));
        action
    }
}
