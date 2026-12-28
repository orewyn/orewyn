//! The zombie of `test:herd`. It stands, and turns into a drowned while a player holds kelp.

use alloc::string::ToString;

use orewyn::chunks::mobs::{MobAction, MobMind, MobSenses, MobWorld};

#[derive(Debug)]
pub(crate) struct Changeling;

impl MobMind for Changeling {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let kelp = Some("minecraft:kelp");
        let shown = senses.players.iter().any(|p| p.held[0].as_deref() == kelp);
        MobAction {
            becomes: shown.then(|| "minecraft:drowned".to_string()),
            ..MobAction::facing(0.0)
        }
    }
}
