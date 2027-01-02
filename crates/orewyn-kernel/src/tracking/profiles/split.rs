//! How the nicknames and skins split by world.

use super::{Given, Profiles};
use crate::kernel::split::{Part, Split};

impl<T> Split for Given<T> {
    fn split(&mut self, part: &Part) -> Self {
        Self(self.0.split(part))
    }

    fn join(&mut self, other: Self) {
        self.0.join(other.0);
    }
}

impl Split for Profiles {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            nicknames,
            skins,
            redraw,
        } = self;
        Self {
            nicknames: nicknames.split(part),
            skins: skins.split(part),
            redraw: redraw.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            nicknames,
            skins,
            redraw,
        } = other;
        self.nicknames.join(nicknames);
        self.skins.join(skins);
        self.redraw.join(redraw);
    }
}
