//! `orewyn:player/place-hanging`, as the plugins are asked it.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::entity_acts::{Asking, Intent};
use crate::kernel::events::wire::EntityAct;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::UseOnBlock;

impl State {
    pub(super) fn asking_hang(
        &mut self,
        player: EntityId,
        used: UseOnBlock,
        hotbar: u8,
        (item, creative): (&str, bool),
        (block, face): (Pos, u8),
    ) -> Option<Asking> {
        let world = self.members.get(&player)?.clone();
        let act = EntityAct::PlaceHanging {
            player: self.handles.ensure(player),
            item: item.to_owned(),
            block,
            face,
        };
        let intent = Intent::Hang {
            used: Box::new(used),
            hotbar,
            item: item.to_owned(),
            creative,
        };
        Some(Asking {
            player: Some(player),
            world,
            act,
            intent,
            loot: Vec::new(),
        })
    }
}
