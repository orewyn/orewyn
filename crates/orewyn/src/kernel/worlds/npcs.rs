//! What plugins ask about NPCs, and how many each may have.

use crate::kernel::store::EntityId;
use crate::model::{Equipped, Hand, Npc, NpcForm};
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

/// What an NPC does once.
#[derive(Debug, Clone, Copy)]
pub enum NpcGesture {
    /// Swings an arm.
    Swing(Hand),
    /// Flashes red and sounds hurt.
    Hurt,
    /// Turns its head for one viewer: yaw and pitch in degrees.
    Turn(EntityId, f32, f32),
}

/// A change of an NPC that is there; none of them spawns one.
#[derive(Debug, Clone)]
pub enum NpcChange {
    /// What it holds and wears; the slots left out are empty.
    Equip(Vec<Equipped>),
    /// The entity it appears as, and how that looks.
    Form(NpcForm),
    /// Whether its name shows.
    NameShown(bool),
    /// Whether each viewer sees it in the viewer's own skin.
    ViewerSkin(bool),
    /// What it does once.
    Gesture(NpcGesture),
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

    /// Asks to change an NPC. Nothing happens when there is none with the number.
    ///
    /// # Errors
    ///
    /// A handle that is not a world.
    pub fn change_npc(
        &self,
        by: &Sender<'_>,
        world: Handle,
        number: u32,
        change: NpcChange,
    ) -> Result<(), String> {
        let key = self.npc_key(by, world, number)?;
        self.push(by, Op::NpcChange { key, change })
    }

    /// Asks to turn an NPC's head for one viewer.
    ///
    /// # Errors
    ///
    /// A handle that is not a world or not a player, or an angle that is not finite.
    pub fn turn_npc(
        &self,
        by: &Sender<'_>,
        world: Handle,
        number: u32,
        viewer: Handle,
        [yaw, pitch]: [f32; 2],
    ) -> Result<(), String> {
        if !yaw.is_finite() || !pitch.is_finite() {
            return Err("an angle is finite".to_owned());
        }
        let viewer = self.player(viewer)?;
        let turn = NpcGesture::Turn(viewer, yaw.rem_euclid(360.0), pitch.clamp(-90.0, 90.0));
        self.change_npc(by, world, number, NpcChange::Gesture(turn))
    }

    /// Stops counting the NPCs that are gone.
    pub(crate) fn forget_npcs(&self, gone: impl Fn(&NpcKey) -> bool) {
        if let Ok(mut q) = self.queue.lock() {
            q.npcs.retain(|k| !gone(k));
        }
    }
}
