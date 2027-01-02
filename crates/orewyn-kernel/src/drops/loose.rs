//! The part of an entity that makes it a loose item or orb.

use crate::model::item::ItemStack;

/// The `Age` of an item that vanilla never ages, despawns or merges.
pub(super) const AGELESS: i32 = -32768;
/// The `PickupDelay` of an item that vanilla never lets a player pick up or merge. A plugin
/// may drop one with a longer delay, which is as endless: a save holds no more than this.
const NEVER: i32 = 32767;

/// What a loose entity is.
#[derive(Debug, Clone)]
pub(crate) enum Content {
    Item(ItemStack),
    Orb(u32),
}

/// The part of an entity that the kernel moves, and lets players pick up.
#[derive(Debug, Clone)]
pub(crate) struct Loose {
    pub content: Content,
    /// Ticks that it has been simulated. It may start below zero, and an item at
    /// [`AGELESS`] stays there.
    pub age: i32,
    /// Ticks until a player can pick it up. It counts down only above zero and below
    /// [`NEVER`], and a player takes it only at zero. A mob also takes a negative one.
    pub delay: i32,
    /// The only player who may pick up an item; `None` for any.
    pub owner: Option<uuid::Uuid>,
    /// The damage it can still take.
    // ponytail: not saved, so a reload heals it. Upgrade path: `Health` in `SavedLoose`.
    pub health: i32,
}

impl Loose {
    /// Counts one tick, as vanilla does. An orb has no age at which it stays.
    pub(super) fn grow_older(&mut self) {
        if self.age != AGELESS || matches!(self.content, Content::Orb(_)) {
            self.age += 1;
        }
    }

    /// Whether no player ever picks it up.
    pub(super) fn never_picked_up(&self) -> bool {
        self.delay >= NEVER
    }

    /// Counts one tick of the pickup delay.
    pub(super) fn wait_less(&mut self) {
        if self.delay > 0 && !self.never_picked_up() {
            self.delay -= 1;
        }
    }

    /// The stack of an item entity; `None` for an orb.
    pub(crate) fn item(&self) -> Option<&ItemStack> {
        match &self.content {
            Content::Item(stack) => Some(stack),
            Content::Orb(_) => None,
        }
    }
}
