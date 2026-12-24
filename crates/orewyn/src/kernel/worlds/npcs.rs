//! What plugins ask about NPCs, and how many each may have.

use crate::model::Npc;
use crate::plugin::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};

/// The most NPCs that one plugin has, over all worlds.
pub const MAX_NPCS: usize = 256;

/// Names an NPC.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NpcKey {
    /// The plugin that spawned it.
    pub plugin: String,
    /// The world it is in.
    pub world: String,
    /// The plugin's number for it, one for each NPC of a world.
    pub number: u32,
}

impl Worlds {
    fn npc_key(&self, by: &Sender<'_>, world: Handle, number: u32) -> Result<NpcKey, String> {
        let world = self
            .handles
            .resolve_world(world)
            .ok_or("not a live world handle")?;
        Ok(NpcKey {
            plugin: by.plugin.to_owned(),
            world,
            number,
        })
    }

    /// Asks to spawn or change an NPC.
    ///
    /// # Errors
    ///
    /// A handle that is not a world, a world that does not exist yet, or a new
    /// NPC when the plugin has [`MAX_NPCS`].
    pub fn spawn_npc(
        &self,
        by: &Sender<'_>,
        world: Handle,
        number: u32,
        npc: Npc,
    ) -> Result<(), String> {
        let key = self.npc_key(by, world, number)?;
        let loaded = self.row(&key.world).is_some();
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if !loaded && !q.pending.contains_key(&key.world) {
            return Err("unavailable in this world: it is not loaded".to_owned());
        }
        if !q.npcs.contains(&key) {
            let owned = q.npcs.iter().filter(|k| k.plugin == key.plugin).count();
            if owned >= MAX_NPCS {
                return Err(format!("a plugin has at most {MAX_NPCS} NPCs"));
            }
            q.npcs.insert(key.clone());
        }
        Self::push_locked(
            &mut q,
            by,
            Op::Npc {
                key,
                npc: Some(npc),
            },
        );
        Ok(())
    }

    /// Asks to remove an NPC.
    ///
    /// # Errors
    ///
    /// A handle that is not a world.
    pub fn remove_npc(&self, by: &Sender<'_>, world: Handle, number: u32) -> Result<(), String> {
        let key = self.npc_key(by, world, number)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        q.npcs.remove(&key);
        Self::push_locked(&mut q, by, Op::Npc { key, npc: None });
        Ok(())
    }

    /// Stops counting the NPCs that are gone.
    pub(crate) fn forget_npcs(&self, gone: impl Fn(&NpcKey) -> bool) {
        if let Ok(mut q) = self.queue.lock() {
            q.npcs.retain(|k| !gone(k));
        }
    }
}
