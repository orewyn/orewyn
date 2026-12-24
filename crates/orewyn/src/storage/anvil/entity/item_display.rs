//! Item displays.

use crate::protocol::NbtCompound;

use super::Display;
use super::fields::{Fields, put};

/// An item display.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemDisplay {
    /// The fields of every display.
    pub display: Display,
    /// The item stack.
    pub item: Option<NbtCompound>,
    /// The display context, such as `ground` or `head`.
    pub context: Option<String>,
}

impl ItemDisplay {
    pub(super) fn read(fields: &mut Fields<'_>) -> Self {
        Self {
            display: Display::read(fields),
            item: fields.take("item"),
            context: fields.take("item_display"),
        }
    }

    pub(super) fn write(&self, out: &mut NbtCompound) {
        self.display.write(out);
        put(out, "item", self.item.as_ref());
        put(out, "item_display", self.context.as_ref());
    }
}
