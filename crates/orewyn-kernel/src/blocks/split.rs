//! How digging and placing split by world.

use std::collections::{BTreeMap, VecDeque};

use super::Blocks;
use crate::kernel::split::{Part, Split, rows};

impl Split for Blocks {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            copied_entities,
            stand,
            digging,
            // By the number of an action: only the events read it, on the tick thread.
            held: _held,
            acks,
            changed,
            blasts,
            entities,
            stored,
            deferred,
            asked,
            editing,
            editors,
        } = self;
        let (gone, stay): (VecDeque<_>, _) = std::mem::take(blasts)
            .into_iter()
            .partition(|(world, _)| part.has_world(world));
        *blasts = stay;
        Self {
            copied_entities: copied_entities.split(part),
            stand: *stand,
            digging: digging.split(part),
            held: BTreeMap::new(),
            acks: acks.split(part),
            changed: changed.split(part),
            blasts: gone,
            entities: entities.split(part),
            stored: stored.split(part),
            deferred: rows(deferred, |d| part.has_world(&d.world)),
            asked: asked.split(part),
            editing: editing.split(part),
            editors: rows(editors, |row| part.has(row.0)),
        }
    }

    fn join(&mut self, mut other: Self) {
        let Self {
            copied_entities,
            stand: _stand,
            digging,
            held,
            acks,
            changed,
            blasts,
            entities,
            stored,
            deferred,
            asked,
            editing,
            editors,
        } = &mut other;
        self.copied_entities.join(std::mem::take(copied_entities));
        self.digging.append(digging);
        self.held.append(held);
        self.acks.append(acks);
        self.changed.append(changed);
        self.blasts.append(blasts);
        self.entities.append(entities);
        self.stored.append(stored);
        self.deferred.append(deferred);
        self.asked.join(std::mem::take(asked));
        self.editing.append(editing);
        self.editors.append(editors);
    }
}
