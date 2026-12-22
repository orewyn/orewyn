//! Requests that plugins make of the worlds: changes, messages and bus sends.

use loam_contracts::Handle;
use loam_model::Text;
use loam_plugin::PluginId;

use super::{Op, Queue, Sender, Sent, Worlds, lock_err};

impl Worlds {
    pub(super) fn push(&self, by: &Sender<'_>, op: Op) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        Self::push_locked(&mut q, by, op);
        Ok(())
    }

    pub(super) fn push_locked(q: &mut Queue, by: &Sender<'_>, op: Op) {
        let who = (
            by.plugin.to_owned(),
            by.world.unwrap_or_default().to_owned(),
            by.region,
        );
        let n = q.op_seq.entry(who.clone()).or_default();
        *n += 1;
        let key = (who.0, who.1, who.2, *n);
        q.ops.push((key, op));
    }

    /// Asks for a temporary world. It starts at the end of the tick.
    ///
    /// # Errors
    ///
    /// A bad or used ID, or no room under `worlds.max`.
    pub fn create(
        &self,
        by: &Sender<'_>,
        id: &str,
        spawn: (f64, f64, f64),
    ) -> Result<Handle, String> {
        let valid = id.parse::<PluginId>().is_ok() && !id.starts_with("minecraft:");
        if !valid {
            return Err(format!(
                "`{id}` is not a world ID (`namespace:name`, not `minecraft`)"
            ));
        }
        let dir = self.dir.read().map_err(|_| lock_err())?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if dir.worlds.contains_key(id) || q.pending.contains(id) {
            return Err(format!("world `{id}` exists"));
        }
        if dir.worlds.len() + q.pending.len() >= self.limits.max_worlds {
            return Err(format!(
                "too many worlds: `worlds.max` is {}",
                self.limits.max_worlds
            ));
        }
        q.pending.insert(id.to_owned());
        Self::push_locked(
            &mut q,
            by,
            Op::Create {
                id: id.to_owned(),
                spawn,
            },
        );
        drop(q);
        drop(dir);
        Ok(self.handles.ensure_world(id))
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
    ) -> Result<(), String> {
        let entity = self
            .handles
            .resolve(player)
            .ok_or("not a live player handle")?;
        let id = self
            .handles
            .resolve_world(world)
            .ok_or("not a live world handle")?;
        // A world created in this tick counts: the changes apply in the order asked, so the
        // move comes after the create.
        let known = self.row(&id).is_some()
            || self
                .queue
                .lock()
                .map_err(|_| lock_err())?
                .pending
                .contains(&id);
        if !known {
            return Err("unavailable in this world: it is not loaded".to_owned());
        }
        self.push(by, Op::Move { entity, world: id })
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

    /// Sends a bus message from a copy to the copy in a world.
    ///
    /// # Errors
    ///
    /// At instance scope, a payload over the limit, too many messages this
    /// tick, or a handle that is not a world.
    pub fn bus_send(&self, by: &Sender<'_>, to: Handle, payload: &[u8]) -> Result<(), String> {
        let to = self
            .handles
            .resolve_world(to)
            .ok_or("not a live world handle")?;
        self.bus_push(by, (to, 0), payload)
    }

    /// Sends a bus message from a region copy to the copy of the same
    /// plugin in another region of its world.
    ///
    /// # Errors
    ///
    /// The sender is not a region copy, the payload is over the limit, or
    /// there are too many messages this tick.
    pub fn bus_send_region(
        &self,
        by: &Sender<'_>,
        to_region: u64,
        payload: &[u8],
    ) -> Result<(), String> {
        let world = by
            .world
            .filter(|_| by.region != 0)
            .ok_or("a region key needs region scope")?;
        self.bus_push(by, (world.to_owned(), to_region), payload)
    }

    /// The number of the next database request of a copy, from 1. It is the
    /// same in a replay.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn database_ticket(&self, by: &Sender<'_>) -> Result<u64, String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let key = (
            by.plugin.to_owned(),
            by.world.unwrap_or_default().to_owned(),
            by.region,
        );
        let ticket = q.tickets.entry(key).or_default();
        *ticket += 1;
        Ok(*ticket)
    }

    fn bus_push(&self, by: &Sender<'_>, to: (String, u64), payload: &[u8]) -> Result<(), String> {
        let from = by
            .world
            .ok_or("the message bus needs world scope; at instance scope there is one copy")?;
        if payload.len() > self.limits.bus_payload {
            return Err(format!(
                "payload of {} bytes is over the limit of {}",
                payload.len(),
                self.limits.bus_payload
            ));
        }
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let key = (by.plugin.to_owned(), from.to_owned(), by.region);
        let n = q.this_tick.entry(key.clone()).or_default();
        if *n >= self.limits.bus_per_tick {
            return Err(format!(
                "more than {} messages in one tick",
                self.limits.bus_per_tick
            ));
        }
        *n += 1;
        let seq = q.seq.entry(key).or_default();
        *seq += 1;
        let seq = *seq;
        q.bus.push(Sent {
            plugin: by.plugin.to_owned(),
            from: from.to_owned(),
            from_region: by.region,
            to: to.0,
            to_region: to.1,
            seq,
            payload: payload.to_vec(),
        });
        Ok(())
    }
}
