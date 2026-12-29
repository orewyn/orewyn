//! The byte form of [`Mount`].

use alloc::vec::Vec;

use crate::world::db::Wire;
use crate::world::mobs::Mount;

impl Wire for Mount {
    fn put(&self, out: &mut Vec<u8>) {
        self.seats.put(out);
        self.saddle.put(out);
        self.steer.put(out);
        self.speed.put(out);
        self.jump.put(out);
        self.flight.put(out);
        u8::from(self.breaks_in).put(out);
        self.wears.put(out);
        self.chest.put(out);
        u8::from(self.dashes).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            seats: Wire::take(input)?,
            saddle: Wire::take(input)?,
            steer: Wire::take(input)?,
            speed: Wire::take(input)?,
            jump: Wire::take(input)?,
            flight: Wire::take(input)?,
            breaks_in: u8::take(input)? != 0,
            wears: Wire::take(input)?,
            chest: Wire::take(input)?,
            dashes: u8::take(input)? != 0,
        })
    }
}
