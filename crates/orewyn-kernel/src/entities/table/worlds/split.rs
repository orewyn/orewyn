//! The tables of the worlds of a part move as values: nothing reads their rows.

use super::Tables;
use crate::kernel::entities::table::Table;
use crate::kernel::split::{Part, Split};

impl Split for Tables {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            slotted,
            slots,
            // The slot of a world and of each of its entities stay, for the table to come
            // back to.
            free: _free,
            at: _at,
            left: _left,
            away: _away,
        } = self;
        let mut out = Self {
            away: true,
            ..Self::default()
        };
        for (world, &slot) in slots.iter().filter(|(world, _)| part.has_world(world)) {
            let mut table = std::mem::take(&mut slotted[slot]);
            table.moved = Some(Vec::new());
            out.slots.insert(world.clone(), out.slotted.len());
            out.slotted.push(table);
        }
        out
    }

    /// Takes the tables back, and notes where what came and went since the split is.
    fn join(&mut self, other: Self) {
        let Self {
            mut slotted,
            slots,
            free: _free,
            at: _at,
            left,
            away: _away,
        } = other;
        for (world, from) in slots {
            let mut table: Table = std::mem::take(&mut slotted[from]);
            let slot = self.slot_of(&world);
            debug_assert!(
                self.slotted[slot].is_empty(),
                "a part filled a world of another"
            );
            for id in table.moved.take().unwrap_or_default() {
                if table.get(&id).is_some() {
                    self.at.insert(id, slot);
                } else if self.at.get(&id) == Some(&slot) {
                    self.at.remove(&id);
                }
            }
            self.slotted[slot] = table;
        }
        self.left.extend(left);
    }
}
