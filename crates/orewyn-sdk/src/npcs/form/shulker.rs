//! How a shulker sits and how far it is open.

use super::NpcForm;

impl NpcForm {
    /// The side of a block that a `shulker` sits on: `down`, `up`, `north`, `south`, `west`
    /// or `east`.
    #[must_use]
    pub fn attach_face(self, side: &str) -> Self {
        self.named("attach_face", side)
    }

    /// How far a `shulker` is open, 0 to 100.
    #[must_use]
    pub fn peek(self, percent: u32) -> Self {
        self.number("peek", percent)
    }
}
