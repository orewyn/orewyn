//! What a line that a plugin asked for runs as: its sender, place and rights.

use uuid::Uuid;

use super::Asked;
use crate::kernel::commands::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The level of a line that no waiting command stands behind: that of a function.
const LEVEL: u8 = 2;

/// A player of level 3 or 4 typed a command of a plugin: the plugin may run lines for them
/// at that level in the same tick.
#[derive(Debug)]
pub(super) struct Grant {
    tick: u64,
    plugin: String,
    sender: Uuid,
    level: u8,
}

impl State {
    pub(crate) fn entity_with_id(&self, id: Uuid) -> Option<EntityId> {
        let entity = || self.entities.all.iter().find(|(_, e)| e.uuid == id);
        self.players
            .get(&id)
            .copied()
            .or_else(|| entity().map(|(k, _)| *k))
    }

    /// Remembers that `by`, a player, typed the command `name` of a plugin.
    pub(crate) fn grant(&mut self, name: &str, by: &Source) {
        let sender = by.player.and_then(|p| self.player_id(p));
        let plugin = self.command_plugin(name);
        let (Some(sender), Some(plugin)) = (sender, plugin) else {
            return;
        };
        let tick = self.tick;
        self.asked.grants.retain(|g| g.tick == tick);
        if by.level > LEVEL {
            self.asked.grants.push(Grant {
                tick,
                plugin,
                sender,
                level: by.level,
            });
        }
    }

    /// The level above [`LEVEL`] that the sender of `ask` gave its plugin in this tick, and
    /// that they still have.
    fn granted(&self, ask: &Asked) -> Option<u8> {
        let sender = ask.sender?;
        let player = *self.players.get(&sender)?;
        let grant = self
            .asked
            .grants
            .iter()
            .find(|g| g.tick == self.tick && g.sender == sender && g.plugin == ask.plugin)?;
        Some(grant.level.min(self.level_of(player)).max(LEVEL))
    }

    pub(super) fn asked_source(&self, ask: &Asked) -> Source {
        let waits = self.consoles.level(ask);
        let most = waits.map(|(level, _)| level);
        let most = most.or_else(|| self.granted(ask)).unwrap_or(LEVEL);
        let level = ask.level.min(most);
        let player = ask.sender.and_then(|p| self.players.get(&p).copied());
        // A plugin that asks for more than the player has answers for the line itself. The
        // level that the instance issued its source with is not one that it asks for, nor is
        // that of a function whose command it runs
        // ([ADR-3597](../../../../docs/adr/ADR-3597-a-plugin-s-source-keeps-its-origin.md)).
        let [issued, carried, ..] = ask.origin.to_le_bytes();
        let raised = waits.is_none()
            && player.is_some_and(|p| {
                let own = self.level_of(p);
                level > own.max(issued) && !self.consoles.in_function(ask, own)
            });
        // What a sign or a reward gave goes with the source, up to the level of the line.
        let carried = (carried > 0).then(|| carried.min(level));
        let given = waits.and_then(|(_, given)| given).max(carried);
        let world = if self.worlds.list().contains(&ask.world) {
            ask.world.clone()
        } else {
            self.worlds.default_world().to_owned()
        };
        Source {
            level,
            given: given.max(raised.then_some(level)),
            rcon: self.consoles.rcon(ask.console, &ask.plugin),
            executor: ask.executor.and_then(|e| self.entity_with_id(e)),
            player,
            world,
            position: ask.position,
            rotation: ask.rotation,
            heard: ask.heard,
            nested: true,
            ..self.source(None)
        }
    }
}
