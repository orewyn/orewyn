//! Requests that plugins make of the worlds: changes and messages.

use crate::model::{ChatLine, PlayerCommand, Text};
use orewyn_contracts::contracts::Handle;

use super::{Op, Queue, Sender, Worlds, lock_err};

mod test_asks;

impl Worlds {
    pub(crate) fn push(&self, by: &Sender<'_>, op: Op) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        Self::push_locked(&mut q, by, op);
        Ok(())
    }

    /// Runs a command line after the call.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn run_command(
        &self,
        by: &Sender<'_>,
        ask: crate::kernel::commands::Asked,
    ) -> Result<(), String> {
        self.push(by, Op::Run(Box::new(ask)))
    }

    pub(super) fn push_locked(q: &mut Queue, by: &Sender<'_>, op: Op) {
        let n = q.op_seq.entry(by.plugin.to_owned()).or_default();
        *n += 1;
        let key = (by.plugin.to_owned(), *n, by.call);
        q.ops.push((key, op));
        // What the kernel queues itself waits for its own points.
        if !by.plugin.is_empty() {
            q.signal.raise();
        }
    }

    /// Asks for a change of an entity, at the end of the tick.
    pub(crate) fn entity(&self, op: crate::kernel::entities::EntityOp) {
        let by = Sender::outside_a_call("");
        if let Ok(mut q) = self.queue.lock() {
            Self::push_locked(&mut q, &by, Op::Entity(op));
        }
    }

    /// Asks to unload a temporary world.
    ///
    /// # Errors
    ///
    /// The handle is not a world, or the world is persistent.
    pub fn unload(&self, by: &Sender<'_>, world: Handle) -> Result<(), String> {
        let (id, row) = self.row_of(world).ok_or("not a live world handle")?;
        if row.persistent {
            return Err(format!("`{id}` is persistent and cannot unload"));
        }
        self.push(by, Op::Unload(id))
    }

    /// Asks to move a player.
    ///
    /// # Errors
    ///
    /// A stale handle, or a world that does not exist yet.
    pub fn move_player(
        &self,
        by: &Sender<'_>,
        player: Handle,
        world: Handle,
        at: Option<(f64, f64, f64)>,
    ) -> Result<(), String> {
        let at = at.map(|(x, y, z)| [x, y, z]);
        self.ask_move(by, player, world, (at, false))
    }

    /// Asks to move a player to a position with no loading screen.
    ///
    /// # Errors
    ///
    /// A stale handle, or a world that does not exist yet.
    pub fn move_player_seamlessly(
        &self,
        by: &Sender<'_>,
        player: Handle,
        world: Handle,
        (x, y, z): (f64, f64, f64),
    ) -> Result<(), String> {
        self.ask_move(by, player, world, (Some([x, y, z]), true))
    }

    fn ask_move(
        &self,
        by: &Sender<'_>,
        player: Handle,
        world: Handle,
        (at, seamless): (Option<[f64; 3]>, bool),
    ) -> Result<(), String> {
        let entity = self.player(player)?;
        let world = self.known_world(world)?;
        self.push(
            by,
            Op::Move {
                entity,
                world,
                at: (at, seamless),
            },
        )
    }

    /// Asks to send a system message.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn message(&self, by: &Sender<'_>, player: Handle, text: Text) -> Result<(), String> {
        let entity = self.player(player)?;
        let command = Box::new(PlayerCommand::Message(text));
        let entity = Some(entity);
        self.push(by, Op::Tell { entity, command })
    }

    /// Shows a player a line of chat.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn chat(&self, by: &Sender<'_>, player: Handle, line: ChatLine) -> Result<(), String> {
        let entity = self.player(player)?;
        let command = Box::new(PlayerCommand::Chat(Box::new(line)));
        let entity = Some(entity);
        self.push(by, Op::Tell { entity, command })
    }

    /// The number of the next request of a copy that is answered later, from 1.
    /// It is the same in a replay.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn reply_ticket(&self, by: &Sender<'_>) -> Result<u64, String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        Ok(Self::ticket_locked(&mut q, by))
    }

    pub(super) fn ticket_locked(q: &mut Queue, by: &Sender<'_>) -> u64 {
        let ticket = q.tickets.entry(by.plugin.to_owned()).or_default();
        *ticket += 1;
        *ticket
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::{SharedHandles, WorldLimits};

    #[test]
    fn a_queued_change_carries_the_number_of_the_call_that_asked_for_it() {
        let limits = WorldLimits {
            max_worlds: 1,
            entities: 1,
        };
        let worlds = Worlds::new(SharedHandles::new(), "t:world".to_owned(), limits);
        for call in [7, 9] {
            let by = Sender {
                plugin: "t:p",
                call,
            };
            let asked = worlds.push(&by, Op::Unload(String::new()));
            assert_eq!(asked, Ok(()));
        }
        let q = worlds.queue.lock().map(|q| {
            let keys = q.ops.iter().map(|(key, _)| (key.1, key.2));
            keys.collect::<Vec<_>>()
        });
        assert_eq!(q.ok(), Some(vec![(1, 7), (2, 9)]));
    }
}
