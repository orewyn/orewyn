//! Which clicks wait for plugins: those that craft and those that end a drag.

use crate::model::item::SlotClick;
use crate::model::{ClientAction, ContainerCraft, ContainerDrag};

use super::click::Board;

/// What the plugins allowed of the click that runs.
pub(super) enum Allowed<'a> {
    /// A click of a client, before any of these events.
    Nothing,
    Craft(&'a ContainerCraft),
    /// The slots of the drag.
    Drag(&'a [i16]),
    /// What the click throws.
    Drop {
        item: &'a str,
        count: u8,
    },
}

/// What has to happen before the click counts.
pub(super) enum Ask {
    /// An event, which counts only if a plugin watches it.
    Plugins(ClientAction),
    /// The drop event, which counts only if a plugin watches it.
    Drop(String, u8),
    /// The grid changed while the plugins decided.
    Refuse,
}

impl Allowed<'_> {
    pub(super) fn ask(&self, click: SlotClick, board: &Board<'_>) -> Option<Ask> {
        let made = board.taken.as_ref();
        let thrown = board.thrown.first();
        let drop = || thrown.map(|t| Ask::Drop(t.kind.name.clone(), t.count));
        match self {
            Self::Drop { item, count } => {
                let same = thrown.is_some_and(|t| t.kind.name == *item && t.count == *count);
                (!same).then_some(Ask::Refuse)
            }
            Self::Nothing => {
                if let Some(made) = made {
                    return Some(Ask::Plugins(ClientAction::ContainerCraft(ContainerCraft {
                        click,
                        item: made.kind.name.clone(),
                        count: made.count,
                    })));
                }
                if thrown.is_some() {
                    return drop();
                }
                if board.dragged.is_empty() {
                    return None;
                }
                let slots = board.dragged.iter().filter_map(|s| i16::try_from(*s).ok());
                Some(Ask::Plugins(ClientAction::ContainerDrag(ContainerDrag {
                    click,
                    slots: slots.collect(),
                })))
            }
            Self::Craft(asked) => {
                let same =
                    made.is_some_and(|m| m.kind.name == asked.item && m.count == asked.count);
                // A thrown result is a drop too, which plugins hear after the craft.
                if same { drop() } else { Some(Ask::Refuse) }
            }
            Self::Drag(_) => None,
        }
    }
}
