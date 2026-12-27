//! Requests that plugins make of the worlds: changes and messages.

use crate::model::Text;
use crate::plugin::contracts::Handle;

use super::{Op, Queue, Sender, Worlds, lock_err};

impl Worlds {
    pub(in crate::kernel) fn push(&self, by: &Sender<'_>, op: Op) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        Self::push_locked(&mut q, by, op);
        Ok(())
    }

    /// Runs a command line after the call.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub(crate) fn run_command(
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
    }

    /// Asks for a change of an entity, at the end of the tick.
    pub(crate) fn entity(&self, op: crate::kernel::entities::EntityOp) {
        let by = Sender {
            plugin: "",
            call: 0,
        };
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
        self.push(by, Op::Unload { id })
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
        let entity = self
            .handles
            .resolve(player)
            .ok_or("not a live player handle")?;
        let id = self.known_world(world)?;
        let at = at.map(|(x, y, z)| [x, y, z]);
        self.push(
            by,
            Op::Move {
                entity,
                world: id,
                at,
            },
        )
    }

    /// Asks to send a system message.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn message(&self, by: &Sender<'_>, player: Handle, text: Text) -> Result<(), String> {
        let entity = self
            .handles
            .resolve(player)
            .ok_or("not a live player handle")?;
        self.push(by, Op::Message { entity, text })
    }

    /// The number of the next database request of a copy, from 1. It is the
    /// same in a replay.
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
            let asked = worlds.push(&by, Op::Unload { id: String::new() });
            assert_eq!(asked, Ok(()));
        }
        let q = worlds.queue.lock().map(|q| {
            let keys = q.ops.iter().map(|(key, _)| (key.1, key.2));
            keys.collect::<Vec<_>>()
        });
        assert_eq!(q.ok(), Some(vec![(1, 7), (2, 9)]));
    }
}
