//! How the deaths split by world.

use super::Deaths;
use crate::kernel::split::{Part, Split, rows};

impl Split for Deaths {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            dead,
            revived,
            fell,
            out,
            dying,
            returning,
            lingering,
            last,
        } = self;
        Self {
            dead: dead.split(part),
            revived: revived.split(part),
            fell: rows(fell, |&player| part.has(player)),
            out: out.split(part),
            dying: dying.split(part),
            returning: returning.split(part),
            lingering: lingering.split(part),
            last: last.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            dead,
            revived,
            fell,
            out,
            dying,
            returning,
            lingering,
            last,
        } = other;
        self.dead.join(dead);
        self.revived.join(revived);
        self.fell.extend(fell);
        self.out.join(out);
        self.dying.join(dying);
        self.returning.join(returning);
        self.lingering.join(lingering);
        self.last.join(last);
    }
}
