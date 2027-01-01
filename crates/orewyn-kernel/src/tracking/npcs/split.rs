//! How what is shown of the NPCs splits by world.

use super::NpcViews;
use crate::kernel::split::{Part, Split, rows};
use crate::kernel::store::EntityId;

impl NpcViews {
    /// The entity IDs of those shown in the worlds of `part`.
    pub(in crate::tracking) fn ids_in<'a>(
        &'a self,
        part: &'a Part,
    ) -> impl Iterator<Item = EntityId> + 'a {
        let worlds = self.shown.iter().filter(|(w, _)| part.has_world(w));
        worlds.flat_map(|(_, shown)| shown.values().map(|(id, ..)| *id))
    }
}

impl Split for NpcViews {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            shown,
            gestures,
            redressed,
        } = self;
        Self {
            shown: shown.split(part),
            gestures: gestures
                .extract_if(.., |(key, ..), _| part.has_world(&key.world))
                .collect(),
            redressed: rows(redressed, |(world, ..)| part.has_world(world)),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            shown,
            mut gestures,
            redressed,
        } = other;
        self.shown.join(shown);
        self.gestures.append(&mut gestures);
        self.redressed.extend(redressed);
    }
}
