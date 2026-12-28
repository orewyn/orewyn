//! Dragging the cursor over several slots.

use crate::model::item::SlotClick;

use super::{Board, Rule};

/// A drag that has started: its kind and the slots it went over.
#[derive(Debug, Clone, Default)]
pub(crate) struct Drag {
    kind: Option<i8>,
    over: Vec<usize>,
}

impl Drag {
    /// A drag of `kind` that went over these slots, to end it after plugins allowed it.
    pub(crate) fn over(kind: i8, over: Vec<usize>) -> Self {
        Self {
            kind: Some(kind),
            over,
        }
    }

    pub(super) fn clear(&mut self) {
        self.kind = None;
        self.over.clear();
    }
}

impl Board<'_> {
    /// The button holds the step in its low two bits (start, add, end) and the kind above
    /// them: 0 shares evenly, 1 places one each, 2 fills each in creative mode.
    pub(super) fn drag(&mut self, click: SlotClick, drag: &mut Drag) {
        let (step, kind) = (click.button & 3, click.button >> 2);
        match step {
            0 => {
                drag.clear();
                if self.cursor.is_some() && (kind < 2 || (kind == 2 && self.creative)) {
                    drag.kind = Some(kind);
                }
            }
            1 if drag.kind == Some(kind) => {
                let at = usize::try_from(click.slot).ok();
                let takes = at.filter(|i| {
                    let (Some(slot), Some(held)) = (self.slots.get(*i), &self.cursor) else {
                        return false;
                    };
                    slot.limit(held, self.recipes) > 0
                        && slot.rule != Rule::Result
                        && slot.stack.as_ref().is_none_or(|s| s.same_as(held))
                });
                if let Some(at) = takes
                    && !drag.over.contains(&at)
                    && self
                        .cursor
                        .as_ref()
                        .is_some_and(|c| kind == 2 || drag.over.len() < usize::from(c.count))
                {
                    drag.over.push(at);
                }
            }
            2 if drag.kind == Some(kind) => {
                self.finish(kind, &drag.over);
                drag.clear();
            }
            _ => drag.clear(),
        }
    }

    fn finish(&mut self, kind: i8, over: &[usize]) {
        let Some(held) = self.cursor.clone() else {
            return;
        };
        let Ok(n) = u8::try_from(over.len()) else {
            return;
        };
        if n == 0 {
            return;
        }
        self.dragged = over.to_vec();
        if kind == 2 {
            for &i in over {
                if let Some(slot) = self.slots.get_mut(i) {
                    slot.stack = held.with_count(slot.limit(&held, self.recipes));
                }
            }
            return;
        }
        let each = if kind == 0 { held.count / n } else { 1 };
        let mut left = Some(held);
        for &i in over {
            self.put(&mut left, i, each);
        }
        self.cursor = left;
    }
}
