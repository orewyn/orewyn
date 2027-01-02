//! How the nicknames split by world.

use super::Nicknames;
use crate::kernel::split::{Part, Split};

impl Split for Nicknames {
    fn split(&mut self, part: &Part) -> Self {
        let Self { of, redraw } = self;
        Self {
            of: of.split(part),
            redraw: redraw.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { of, redraw } = other;
        self.of.join(of);
        self.redraw.join(redraw);
    }
}
