//! `host:blocks/write.set-block-entities` and `wake`
//! ([ADR 0560](../../../../docs/adr/0560-large-builds-by-plugins.md)).

use crate::model::SchematicEntity;
use crate::plugin::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};

/// The most bytes of block entities that one plugin writes in one tick, and of saved
/// entities that it places.
const MAX_WRITE: usize = 4 << 20;
/// The most saved entities that one plugin places in one tick.
const MAX_RESTORED: usize = 4096;

fn too_many() -> String {
    format!(
        "a plugin places at most {MAX_RESTORED} entities and {MAX_WRITE} bytes of them in one tick"
    )
}

/// What is noted on an entity that a plugin places with a tag.
fn mark(by: &Sender<'_>, tag: u32) -> String {
    format!("{tag} {}", by.plugin)
}

impl Worlds {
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
        let format = self.item_data()?.format.clone();
        let format = format.ok_or("this instance keeps no block entities")?;
        let entities = entities
            .into_iter()
            .map(|(at, nbt)| Ok((at, format.check(&nbt)?)))
            .collect::<Result<_, String>>()?;
        Self::push_locked(&mut q, by, Op::SetBlockEntities(world, entities));
        Ok(())
    }

    /// Asks to place saved entities with `at` as their origin, at the end of the tick. With a
    /// `tag`, [`Self::remove_restored`] takes them away again.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or more entities or bytes than a plugin may place in one
    /// tick.
    pub fn restore_entities(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: [i32; 3],
        entities: &[SchematicEntity],
        tag: Option<u32>,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let mark = tag.map(|t| mark(by, t));
        let format = self.item_data()?.format.clone();
        let format = format.ok_or("this instance keeps no entities")?;
        let mut size: usize = entities.iter().map(|e| e.data.len()).sum();
        if size > MAX_WRITE || entities.len() > MAX_RESTORED {
            return Err(too_many());
        }
        let mut count = 0;
        let mut read = Vec::with_capacity(entities.len());
        for entity in entities {
            let (entity, with_riders) = format
                .schematic_entity(entity, mark.as_deref())
                .ok_or_else(|| format!("the data of a `{}` cannot be placed", entity.id))?;
            count += with_riders;
            read.push(entity);
        }
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        for (_, op) in q.ops.iter().filter(|(k, _)| k.0 == by.plugin) {
            if let Op::RestoreEntities {
                entities,
                count: waiting,
                ..
            } = op
            {
                count += waiting;
                size += entities.iter().map(|e| e.nbt.len()).sum::<usize>();
            }
        }
        if count > MAX_RESTORED || size > MAX_WRITE {
            return Err(too_many());
        }
        let restore = Op::RestoreEntities {
            world,
            at,
            entities: read,
            count,
        };
        Self::push_locked(&mut q, by, restore);
        Ok(())
    }

    /// Asks to remove, at the end of the tick, the entities of a world that this plugin placed
    /// with `tag`.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub fn remove_restored(&self, by: &Sender<'_>, world: Handle, tag: u32) -> Result<(), String> {
        let world = self.known(world)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let remove = Op::RemoveRestored(world, mark(by, tag));
        Self::push_locked(&mut q, by, remove);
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
