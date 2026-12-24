//! The sounds of the blocks that redstone makes sound.

use orewyn_shared::world::behaviour::Signals;

use super::Sounds;

impl Sounds {
    /// What note blocks, bells, copper bulbs and big dripleaves sound like, and their block IDs.
    pub(crate) fn signals(&self) -> Option<Signals> {
        let id = |key: &str| self.used.get(key).copied();
        Some(Signals {
            // One for each of vanilla's instruments; a custom head has no sound.
            notes: std::array::from_fn(|i| id(&format!("note.{i}"))),
            bell: id("block.bell.use")?,
            bulb: [
                id("block.copper_bulb.turn_off")?,
                id("block.copper_bulb.turn_on")?,
            ],
            shelf: [id("block.shelf.deactivate")?, id("block.shelf.activate")?],
            dripleaf: [
                id("block.big_dripleaf.tilt_down")?,
                id("block.big_dripleaf.tilt_up")?,
            ],
            note_block: id("id.note_block")?,
            bell_block: id("id.bell")?,
        })
    }
}
