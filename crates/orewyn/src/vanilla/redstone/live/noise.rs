//! The sounds of the blocks and the block IDs that their block events name.

use orewyn_shared::world::behaviour::{Effect, Sound, Vary};

use super::RedstoneLive;
use crate::vanilla::redstone::{BlockId, Noise};

/// A sound at a fixed pitch.
fn sound(id: u32, volume: f32, pitch: f32) -> Sound {
    Sound {
        id,
        volume,
        pitch,
        vary: Vary::No,
    }
}

impl RedstoneLive {
    pub(super) fn noise(&self, noise: Noise) -> Option<Effect> {
        let signals = self.signals.as_ref()?;
        Some(match noise {
            Noise::Note { instrument, note } => {
                let id = signals.notes.get(usize::from(instrument)).copied()??;
                // A mob head has one pitch, a tuned instrument two octaves.
                let pitch = if instrument >= crate::vanilla::redstone::state::HEADS {
                    1.0
                } else {
                    ((f32::from(note) - 12.0) / 12.0).exp2()
                };
                Effect::Record(sound(id, 3.0, pitch))
            }
            Noise::Bell => Effect::Sound(sound(signals.bell, 2.0, 1.0)),
            Noise::Shelf { powered } => {
                let [off, on] = signals.shelf;
                Effect::Sound(sound(if powered { on } else { off }, 1.0, 1.0))
            }
            Noise::Bulb { lit } => {
                let [off, on] = signals.bulb;
                Effect::Sound(sound(if lit { on } else { off }, 1.0, 1.0))
            }
            Noise::Tilt { up } => {
                let [down_sound, up_sound] = signals.dripleaf;
                Effect::Sound(Sound {
                    vary: Vary::Up(0.4),
                    ..sound(if up { up_sound } else { down_sound }, 1.0, 0.8)
                })
            }
        })
    }

    /// The ID in the block registry of the block of a block event.
    pub(super) fn sent_block(&self, state: u32, block: BlockId) -> Option<u32> {
        if let Some(signals) = &self.signals {
            if self.engine.is_note_block(state) {
                return Some(signals.note_block);
            }
            if self.engine.is_bell(state) {
                return Some(signals.bell_block);
            }
        }
        let [plain, sticky] = self.pistons?.blocks;
        Some(if self.sticky == Some(block) {
            sticky
        } else {
            plain
        })
    }
}
