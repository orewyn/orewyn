//! Requests that plugins make of the worlds: changes, messages and bus sends.

use loam_contracts::Handle;
use loam_model::Text;
use loam_plugin::PluginId;

use super::{Op, Sent, Worlds, lock_err};

impl Worlds {
    fn push(&self, op: Op) -> Result<(), String> {
        self.queue.lock().map_err(|_| lock_err())?.ops.push(op);
        Ok(())
    }

    /// Asks for a temporary world. It starts at the end of the tick.
    ///
    /// # Errors
    ///
    /// A bad or used ID, or no room under `worlds.max`.
    pub fn create(&self, id: &str, spawn: (f64, f64, f64)) -> Result<Handle, String> {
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
        q.ops.push(Op::Create {
            id: id.to_owned(),
            spawn,
        });
        drop(q);
        drop(dir);
        Ok(self.handles.ensure_world(id))
    }

    /// Asks to unload a temporary world.
    ///
    /// # Errors
    ///
    /// The handle is not a world, or the world is persistent.
    pub fn unload(&self, world: Handle) -> Result<(), String> {
        let (id, row) = self.row_of(world).ok_or("not a live world handle")?;
        if row.persistent {
            return Err(format!("`{id}` is persistent and cannot unload"));
        }
        self.push(Op::Unload { id })
    }

    /// Asks to move a player.
    ///
    /// # Errors
    ///
    /// A stale handle, or a world that does not exist yet.
    pub fn move_player(&self, player: Handle, world: Handle) -> Result<(), String> {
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
        self.push(Op::Move { entity, world: id })
    }

    /// Asks to send a system message.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn message(&self, player: Handle, text: Text) -> Result<(), String> {
        let entity = self
            .handles
            .resolve(player)
            .ok_or("not a live player handle")?;
        self.push(Op::Message { entity, text })
    }

    /// Sends a bus message from a copy of `plugin` in world `from`.
    ///
    /// # Errors
    ///
    /// At instance scope, a payload over the limit, too many messages this
    /// tick, or a handle that is not a world.
    pub fn bus_send(
        &self,
        plugin: &str,
        from: Option<&str>,
        to: Handle,
        payload: &[u8],
    ) -> Result<(), String> {
        let from =
            from.ok_or("the message bus needs world scope; at instance scope there is one copy")?;
        if payload.len() > self.limits.bus_payload {
            return Err(format!(
                "payload of {} bytes is over the limit of {}",
                payload.len(),
                self.limits.bus_payload
            ));
        }
        let to = self
            .handles
            .resolve_world(to)
            .ok_or("not a live world handle")?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let key = (plugin.to_owned(), from.to_owned());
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
            plugin: plugin.to_owned(),
            from: from.to_owned(),
            to,
            seq,
            payload: payload.to_vec(),
        });
        Ok(())
    }
}
