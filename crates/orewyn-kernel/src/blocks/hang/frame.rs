//! Where an item frame goes.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{Frame, PlacedBody, hanging_middle};

use super::{Planned, geometry, hanging, taken};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;

impl State {
    pub(super) fn plan_frame(
        &self,
        chunks: &WorldChunks,
        clicked: Pos,
        face: u8,
        glowing: bool,
        random: &mut TickRandom,
    ) -> Option<Planned> {
        let block = geometry::step(clicked, face, 1);
        let kinds = &self.player_settings.items.paintings;
        let taken = taken(chunks, kinds, block, face, false);
        if !geometry::holds(chunks, &[block], face) || taken.contains(&block) {
            return None;
        }
        let body = PlacedBody::Frame(Frame {
            glowing,
            block: block.into(),
            facing: face,
            ..Frame::default()
        });
        let name = if glowing {
            "glow_item_frame"
        } else {
            "item_frame"
        };
        let at = hanging_middle(block.into(), face, [1, 1]);
        Some(hanging(body, vec![block], at.into(), face, name, random))
    }
}
