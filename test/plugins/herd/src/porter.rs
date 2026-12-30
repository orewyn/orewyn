//! The goat of `test:herd`: it takes an emerald that lies by it, holds it for two seconds and
//! throws it to a place four blocks along x. A click with a carrot uses it up, one with a
//! bottle fills it with honey, and one with a stick does nothing.

use alloc::string::ToString;

use orewyn::chunks::mobs::{ClickAnswer, MobAction, MobMind, MobSenses, MobWorld};

/// How long it holds what it took.
const HELD: u32 = 40;

/// What the goat keeps from tick to tick.
#[derive(Debug, Default)]
pub struct Porter {
    held: u32,
    thrown: bool,
}

impl MobMind for Porter {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let mut action = MobAction::facing(senses.yaw);
        action.answer = senses.clicked.and_then(|click| match click.item.as_str() {
            "minecraft:carrot" => Some(ClickAnswer::Use),
            "minecraft:glass_bottle" => {
                Some(ClickAnswer::Become("minecraft:honey_bottle".to_string()))
            }
            _ => None,
        });
        if senses.held.is_some() {
            self.held += 1;
            if self.held == HELD {
                let [x, y, z] = senses.feet.into();
                action.throw_item = Some([x + 4.0, y, z].into());
                self.thrown = true;
            }
        } else if !self.thrown {
            action.take = senses.items.first().map(|item| item.id);
        }
        action
    }
}
