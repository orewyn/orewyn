//! What plugins ask about sounds, and how often.

use crate::model::{NamedSound, PlayerCommand, SoundCategory, SoundFrom};
use crate::plugin::contracts::Handle;

use super::{ClientOp, Op, Sender, SoundSource, Worlds, lock_err};

/// The most sounds that one plugin plays or stops for one player in one tick.
pub const MAX_SOUNDS_PER_TICK: u32 = 32;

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
        let command = PlayerCommand::StopSound { name, category };
        self.push_sound(by, listener, ClientOp::Show(command))
    }

    fn push_sound(&self, by: &Sender<'_>, listener: Handle, op: ClientOp) -> Result<(), String> {
        let entity = self.player(listener)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let who = (
            by.plugin.to_owned(),
            by.world.unwrap_or_default().to_owned(),
            by.region,
            entity,
        );
        let sent = q.sounds.entry(who).or_default();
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
