//! How what others see of bodies splits by world.

use super::Bodies;
use crate::kernel::split::{Part, Split, rows};

impl Split for Bodies {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            worn,
            stands,
            dressed,
            redescribed,
            changed,
            swings,
            asked,
            cracks,
            hurts,
            deaths,
        } = self;
        Self {
            worn: worn.split(part),
            stands: stands.split(part),
            dressed: rows(dressed, |(id, _)| part.has(*id)),
            redescribed: redescribed.split(part),
            changed: changed.split(part),
            swings: swings.split(part),
            asked: rows(asked, |(id, ..)| part.has(*id)),
            cracks: cracks.split(part),
            hurts: rows(hurts, |(id, _)| part.has(*id)),
            deaths: rows(deaths, |&id| part.has(id)),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            worn,
            stands,
            dressed,
            redescribed,
            changed,
            swings,
            asked,
            cracks,
            hurts,
            deaths,
        } = other;
        self.worn.join(worn);
        self.stands.join(stands);
        self.dressed.extend(dressed);
        self.redescribed.join(redescribed);
        self.changed.join(changed);
        self.swings.join(swings);
        self.asked.extend(asked);
        self.cracks.join(cracks);
        self.hurts.extend(hurts);
        self.deaths.extend(deaths);
    }
}
