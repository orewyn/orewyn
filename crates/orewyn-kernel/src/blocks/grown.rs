//! Bone meal and whole trees that a plugin asks for, and the answer whether something grew.

use orewyn_shared::world::behaviour::{Growing, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::react::Reactor;
use super::write::Editor;
use crate::kernel::tick::State;
use crate::model::HostReply;

/// The sender of the answer.
const GROWN: &str = "host:blocks/grown";

/// Keeps the rolls of a plugin's growth apart from the other random numbers.
const SALT: u64 = u64::from_le_bytes(*b"plugrows");

impl State {
    /// Grows as the plugin that claims the block says, or else by the rule of the core, and
    /// answers `plugin`.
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
        let grew = claimed.unwrap_or_else(|| self.grow_now(world, pos, how));
        let reply = HostReply {
            plugin,
            ticket,
            bytes: vec![u8::from(grew)],
        };
        self.host_reply(GROWN, reply);
    }

    /// Grows by the rule of the core: whether the block took it.
    fn grow_now(&mut self, world: &str, pos: Pos, how: Growing) -> bool {
        let watched = self.watched_changes();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        let [x, y, z] = pos.map(|v| u64::from(v.cast_unsigned()));
        let seed = chunks.seed().cast_unsigned();
        let mut random = TickRandom::new(&[seed, SALT, self.tick, x, y, z]);
        let done = chunks
            .providers
            .blocks
            .iter()
            .find_map(|b| b.grow_now(chunks, pos, how, &mut random));
        // A tree without room is an empty reaction.
        let Some(reaction) = done.filter(|r| *r != Reaction::default()) else {
            return false;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        Reactor {
            editor: Editor::new(chunks, changed),
            world,
            actor: None,
            watched,
            deferred: &mut self.blocks.deferred,
        }
        .react(reaction);
        true
    }
}
