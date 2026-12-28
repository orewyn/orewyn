//! Explosions, and what they leave in the air.

use super::Sim;
use crate::kernel::blocks::write::Editor;

impl Sim {
    /// The blocks of an explosion of `radius` at `center`, as TNT takes them: the rays draw
    /// what vanilla's level draws after `setSeed(seed)`.
    pub fn explode(&mut self, center: [f64; 3], radius: f32, seed: i64) {
        self.chunks.blasts = crate::kernel::path::JavaRandom::new(seed.cast_unsigned());
        self.take_blocks(center, radius, false);
    }

    /// Takes the blocks of the explosions that the tick set off, as a world without entities
    /// does.
    pub(super) fn explode_due(&mut self) {
        for number in std::mem::take(&mut self.changed.wrecked) {
            self.chunks.carts.take(number);
        }
        for blast in std::mem::take(&mut self.changed.blasts) {
            self.take_blocks(blast.center, blast.radius, blast.spares_rails);
        }
    }

    fn take_blocks(&mut self, center: [f64; 3], radius: f32, spares: bool) {
        let taken = crate::kernel::explosion::taken(&mut self.chunks, center, radius, spares);
        let air = self.chunks.air();
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        for pos in taken {
            editor.set(pos, air, true);
        }
    }

    /// How many blocks are in the air.
    #[must_use]
    pub fn falling(&self) -> usize {
        self.chunks.falls.iter().count()
    }
}
