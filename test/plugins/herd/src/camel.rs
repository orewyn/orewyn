//! A camel: it sits down while its rider holds paper, and gets up when they push it on.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};

#[derive(Debug)]
pub(crate) struct Camel;

impl MobMind for Camel {
    fn tick(&mut self, senses: MobSenses<'_>, _world: &mut dyn MobWorld) -> MobAction {
        let driver = senses.riders.first();
        let held = senses.players.iter().find(|p| Some(&p.id) == driver);
        let sit = held.is_some_and(|p| p.held[0].as_deref() == Some("minecraft:paper"));
        let looks = if sit {
            MobLooks::default().flag("sitting", true)
        } else if senses.sitting && senses.pushed {
            MobLooks::default().flag("sitting", false)
        } else {
            MobLooks::default()
        };
        MobAction {
            looks,
            ..MobAction::facing(0.0)
        }
    }
}
