//! Bone meal and whole trees that a plugin asks for, and the answer whether something grew.

use orewyn_shared::world::behaviour::{Growing, Pos};

use crate::kernel::tick::State;
use crate::model::HostReply;

/// The sender of the answer.
const GROWN: &str = "host:blocks/grown";

impl State {
    /// Grows as the plugin that claims the block says, and answers `plugin`. Nothing grows on
    /// a block that nobody claims.
    pub(super) fn grow_asked(
        &mut self,
        world: &str,
        pos: Pos,
        how: Growing,
        plugin: String,
        ticket: u64,
    ) {
        let claimed = match how {
            Growing::BoneMeal => self.meal_claimed(world, pos),
            Growing::Tree => self.tree_claimed(world, pos),
        };
        let grew = claimed.unwrap_or(false);
        let reply = HostReply {
            plugin,
            ticket,
            bytes: vec![u8::from(grew)],
        };
        self.host_reply(GROWN, reply);
    }
}
