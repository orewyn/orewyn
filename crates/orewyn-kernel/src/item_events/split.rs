//! How what waits on items splits by world.

use std::collections::BTreeMap;

use super::{Intent, ItemEvents};
use crate::kernel::split::{Part, Split, rows};

impl Split for ItemEvents {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            new,
            held,
            next,
            picking,
            refused,
        } = self;
        let held: BTreeMap<_, _> = held
            .extract_if(.., |_, asked| part.has(asked.player))
            .collect();
        // The item entities that the held pickups are about go with them.
        let picked = held.values().filter_map(|asked| match asked.intent {
            Intent::Pickup(entity) => picking.take(&entity),
            _ => None,
        });
        Self {
            picking: picked.collect(),
            new: rows(new, |ticket| held.contains_key(ticket)),
            held,
            next: next.split(part),
            refused: refused
                .extract_if(.., |&(_, player), _| part.has(player))
                .collect(),
        }
    }

    fn join(&mut self, mut other: Self) {
        let Self {
            new,
            held,
            next,
            picking,
            refused,
        } = &mut other;
        self.new.append(new);
        self.held.append(held);
        self.next.join(std::mem::take(next));
        self.picking.append(picking);
        self.refused.append(refused);
    }
}
