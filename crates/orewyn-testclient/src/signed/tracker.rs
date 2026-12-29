//! The messages that the client saw last, as vanilla's
//! `LastSeenMessagesTracker`.

use crate::net::auth::chat::{Signature, WINDOW};

#[derive(Debug, Default)]
pub(super) struct Tracker {
    /// Each with whether it is not acknowledged yet.
    slots: [Option<(Signature, bool)>; WINDOW],
    tail: usize,
    offset: i32,
    last: Option<Signature>,
}

impl Tracker {
    /// Notes a message that was shown, and gives how many were since the last
    /// acknowledgement.
    pub(super) fn add(&mut self, signature: &Signature) -> i32 {
        if self.last.as_ref() != Some(signature) {
            self.last = Some(*signature);
            if let Some(slot) = self.slots.get_mut(self.tail) {
                *slot = Some((*signature, true));
            }
            self.tail = (self.tail + 1) % WINDOW;
            self.offset += 1;
        }
        self.offset
    }

    /// Forgets a deleted message that was not acknowledged yet.
    pub(super) fn ignore_pending(&mut self, signature: &Signature) {
        for slot in &mut self.slots {
            if slot.is_some_and(|(s, pending)| pending && s == *signature) {
                *slot = None;
                break;
            }
        }
    }

    /// The offset since the last acknowledgement, which starts over.
    pub(super) fn take_offset(&mut self) -> i32 {
        std::mem::take(&mut self.offset)
    }

    /// The acknowledgement that goes with a message: the offset, the window as
    /// bits and the signatures in it, oldest first.
    pub(super) fn update(&mut self) -> (i32, [u8; 3], Vec<Signature>) {
        let mut bits = 0_u32;
        let mut seen = Vec::new();
        for i in 0..WINDOW {
            let at = (self.tail + i) % WINDOW;
            if let Some(Some((signature, pending))) = self.slots.get_mut(at) {
                bits |= 1 << i;
                *pending = false;
                seen.push(*signature);
            }
        }
        let [low, middle, high, _] = bits.to_le_bytes();
        (self.take_offset(), [low, middle, high], seen)
    }
}
