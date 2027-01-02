//! What plugins ask about sounds, and how often.

use crate::kernel::store::EntityId;
use crate::model::{NamedSound, PlayerCommand, SoundCategory, SoundFrom, StoppedSound};
use orewyn_contracts::contracts::Handle;

use super::share::Limit;
use super::{ClientOp, Op, Sender, SoundSource, Worlds, lock_err};

/// The most sounds that one plugin plays or stops for one player in one tick.
pub const MAX_SOUNDS_PER_TICK: u32 = 32;

/// The most sounds that one plugin plays at places of worlds in one tick.
pub const MAX_WORLD_SOUNDS_PER_TICK: usize = 256;

/// A sound that a plugin plays at a place of a world.
#[derive(Debug)]
pub struct WorldSound {
    /// The world.
    pub world: String,
    /// The place.
    pub at: [f64; 3],
    /// What plays.
    pub sound: NamedSound,
    /// The player who does not hear it, as their client has played it.
    pub except: Option<EntityId>,
}

/// Where a plugin says a sound comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundOrigin {
    /// A place.
    Place([f64; 3]),
    /// A player, by handle.
    Player(Handle),
    /// The plugin's NPC with this number.
    Npc(u32),
}

impl Worlds {
    /// Asks to play a sound to one player.
    ///
    /// # Errors
    ///
    /// A stale handle, or more than [`MAX_SOUNDS_PER_TICK`] in this tick.
    pub fn play_sound(
        &self,
        by: &Sender<'_>,
        listener: Handle,
        origin: SoundOrigin,
        sound: NamedSound,
    ) -> Result<(), String> {
        let op = match origin {
            SoundOrigin::Place(at) => {
                ClientOp::Show(PlayerCommand::Sound(SoundFrom::Place(at), sound))
            }
            SoundOrigin::Player(source) => {
                ClientOp::Sound(SoundSource::Player(self.player(source)?), sound)
            }
            SoundOrigin::Npc(number) => {
                let plugin = by.plugin.to_owned();
                ClientOp::Sound(SoundSource::Npc { plugin, number }, sound)
            }
        };
        self.push_sound(by, listener, op)
    }

    /// Asks to play a sound at a place of a world to every player near enough to hear it,
    /// but `except`.
    ///
    /// # Errors
    ///
    /// A stale handle, or more than [`MAX_WORLD_SOUNDS_PER_TICK`] in this tick.
    pub fn play_world_sound(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: [f64; 3],
        sound: NamedSound,
        except: Option<Handle>,
    ) -> Result<(), String> {
        let world = self.known_world(world)?;
        let except = except.map(|p| self.player(p)).transpose()?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if q.share.used(by.plugin, Limit::WorldSounds).0 >= MAX_WORLD_SOUNDS_PER_TICK {
            return Err(format!(
                "at most {MAX_WORLD_SOUNDS_PER_TICK} sounds a tick at places of worlds"
            ));
        }
        q.share.record(by.plugin, Limit::WorldSounds, 1, 0);
        let op = Op::WorldSound(WorldSound {
            world,
            at,
            sound,
            except,
        });
        Self::push_locked(&mut q, by, op);
        Ok(())
    }

    /// Asks to stop sounds of one player: by name, by category, both or all.
    ///
    /// # Errors
    ///
    /// As for [`Self::play_sound`].
    pub fn stop_sound(
        &self,
        by: &Sender<'_>,
        listener: Handle,
        name: Option<String>,
        category: Option<SoundCategory>,
    ) -> Result<(), String> {
        let command = PlayerCommand::StopSound(StoppedSound { name, category });
        self.push_sound(by, listener, ClientOp::Show(command))
    }

    fn push_sound(&self, by: &Sender<'_>, listener: Handle, op: ClientOp) -> Result<(), String> {
        let entity = self.player(listener)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let who = (by.plugin.to_owned(), entity);
        let sent = q.share.sounds.entry(who).or_default();
        if *sent >= MAX_SOUNDS_PER_TICK {
            return Err(format!(
                "at most {MAX_SOUNDS_PER_TICK} sounds a tick for one player"
            ));
        }
        *sent += 1;
        Self::push_locked(&mut q, by, Op::Client { entity, op });
        Ok(())
    }
}
