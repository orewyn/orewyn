//! `host:blocks/write.set-block-entities` and `wake`
//! ([ADR 0560](../../../../docs/adr/0560-large-builds-by-plugins.md)).

use std::sync::Arc;

use crate::model::item::ContainerFormat;
use crate::plugin::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};

/// The most bytes of block entities that one plugin writes in one tick.
const MAX_WRITE: usize = 4 << 20;

impl Worlds {
    /// Sets how block entities are stored.
    pub(crate) fn set_block_entity_format(&self, format: Option<Arc<dyn ContainerFormat>>) {
        if let Ok(mut f) = self.format.write() {
            *f = format;
        }
    }

    /// Asks to set block entities of a world at the end of the tick.
    ///
    /// # Errors
    ///
    /// A handle that is no world, bytes that are no block entity, or more bytes than a plugin
    /// may write in one tick.
    pub fn set_block_entities(
        &self,
        by: &Sender<'_>,
        world: Handle,
        entities: Vec<([i32; 3], Vec<u8>)>,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let asked: usize = entities.iter().map(|(_, nbt)| nbt.len()).sum();
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let waiting: usize = q
            .ops
            .iter()
            .filter(|(k, _)| k.0 == by.plugin)
            .map(|(_, op)| match op {
                Op::SetBlockEntities(_, e) => e.iter().map(|(_, nbt)| nbt.len()).sum(),
                _ => 0,
            })
            .sum();
        if waiting + asked > MAX_WRITE {
            return Err(format!(
                "a plugin writes at most {MAX_WRITE} bytes of block entities in one tick; {waiting} wait and {asked} more were asked"
            ));
        }
        let format = self.format.read().map_err(|_| lock_err())?.clone();
        let format = format.ok_or("this instance keeps no block entities")?;
        let entities = entities
            .into_iter()
            .map(|(at, nbt)| Ok((at, format.check(&nbt)?)))
            .collect::<Result<_, String>>()?;
        Self::push_locked(&mut q, by, Op::SetBlockEntities(world, entities));
        Ok(())
    }

    /// Asks for one message to this copy in the next tick. Asking again in the same tick
    /// changes nothing.
    ///
    /// # Errors
    ///
    /// When the queue cannot be reached.
    pub fn wake_later(&self, by: &Sender<'_>) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let world = by.world.unwrap_or_default();
        let waits = q.ops.iter().any(|(_, op)| {
            matches!(op, Op::Wake { plugin, world: w, region }
                if plugin == by.plugin && w == world && *region == by.region)
        });
        if !waits {
            let wake = Op::Wake {
                plugin: by.plugin.to_owned(),
                world: world.to_owned(),
                region: by.region,
            };
            Self::push_locked(&mut q, by, wake);
        }
        Ok(())
    }
}
