//! What happens around a click: a drag that waited for plugins, and the new maps.

use crate::model::item::{Maps, NewMap, SlotClick};

use super::super::allowed::Allowed;
use super::super::click::Drag;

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
