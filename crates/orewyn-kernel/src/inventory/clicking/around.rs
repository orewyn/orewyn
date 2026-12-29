//! What happens around a click: a drag that waited for plugins, and the new maps.

use crate::model::item::{Maps, NewMap, SlotClick};

use super::super::allowed::{Allowed, Ask};
use super::super::click::{Board, Drag};
use crate::kernel::item_events::{DROP, DropFrom};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Takes up again the drag that plugins were asked about.
pub(super) fn resume_drag(drag: &mut Drag, click: SlotClick, allowed: &Allowed<'_>) {
    if let Allowed::Drag(slots) = allowed {
        let over = slots.iter().filter_map(|s| usize::try_from(*s).ok());
        *drag = Drag::over(click.button >> 2, over.collect());
    }
}

/// Saves the new maps of a click, before an item names one. `false` if that failed.
pub(super) fn save_maps(maps: Option<&dyn Maps>, new: &[NewMap]) -> bool {
    let Some(maps) = maps.filter(|_| !new.is_empty()) else {
        return true;
    };
    maps.save(new)
        .inspect_err(|e| tracing::error!(exception.message = %e, "a map was not saved"))
        .is_ok()
}

impl State {
    /// `None` if the click counts now. A craft or a drag may wait for the plugins
    /// (`false`) or be refused (`true`), and the client is shown the screen again.
    pub(super) fn held_back(
        &mut self,
        player: EntityId,
        click: SlotClick,
        allowed: &Allowed<'_>,
        board: &Board<'_>,
    ) -> Option<bool> {
        match allowed.ask(click, board)? {
            Ask::Plugins(action) => {
                if self.raise_screen(player, action) {
                    return Some(false);
                }
                // Nothing watches the craft of a thrown result: the drop is still asked about.
                let thrown = board.thrown.first()?;
                self.held_drop(player, click, &thrown.kind.name, thrown.count)
            }
            Ask::Drop(item, count) => self.held_drop(player, click, &item, count),
            Ask::Refuse => Some(true),
        }
    }

    /// Holds the click back while plugins decide on its drop.
    fn held_drop(
        &mut self,
        player: EntityId,
        click: SlotClick,
        item: &str,
        count: u8,
    ) -> Option<bool> {
        if !self.watched(DROP) {
            return None;
        }
        self.hold_drop(player, item, count, DropFrom::Click(click));
        Some(false)
    }
}
