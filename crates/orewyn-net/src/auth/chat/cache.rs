//! The signatures a client keeps, so that the server can name one by its
//! slot and not send it again.

use std::collections::{BTreeSet, VecDeque};

use super::Signature;

/// How many signatures a client keeps.
pub const CACHE_SLOTS: usize = 128;

/// The server's copy of the cache of one client. It must change exactly as
/// the client's does.
#[derive(Debug, Clone)]
pub struct SignatureCache {
    slots: Box<[Option<Signature>]>,
}

impl Default for SignatureCache {
    fn default() -> Self {
        Self {
            slots: vec![None; CACHE_SLOTS].into_boxed_slice(),
        }
    }
}

impl SignatureCache {
    /// The slot that holds `signature`, if one does.
    #[must_use]
    pub fn pack(&self, signature: &Signature) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.as_ref() == Some(signature))
    }

    /// The signature in `slot`: what a client reads where one was named by
    /// its place.
    #[must_use]
    pub fn unpack(&self, slot: usize) -> Option<&Signature> {
        self.slots.get(slot)?.as_ref()
    }

    /// Takes in a message that was sent: its signature goes to slot 0, then
    /// those it saw, newest first. What was in the way moves down.
    pub fn push(&mut self, last_seen: &[Signature], signature: &Signature) {
        let mut queue: VecDeque<Signature> = last_seen.iter().copied().collect();
        queue.push_back(*signature);
        let new: BTreeSet<Signature> = queue.iter().copied().collect();
        for slot in &mut self.slots {
            let Some(next) = queue.pop_back() else {
                break;
            };
            if let Some(old) = slot.replace(next)
                && !new.contains(&old)
            {
                queue.push_front(old);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CACHE_SLOTS, SignatureCache};

    fn signature(n: u8) -> [u8; 256] {
        [n; 256]
    }

    fn slots(cache: &SignatureCache, names: &[u8]) -> Vec<Option<usize>> {
        names.iter().map(|&n| cache.pack(&signature(n))).collect()
    }

    #[test]
    fn a_message_takes_the_first_slots_newest_first() {
        let mut cache = SignatureCache::default();
        assert_eq!(cache.pack(&signature(1)), None);
        cache.push(&[signature(1), signature(2)], &signature(3));
        assert_eq!(slots(&cache, &[3, 2, 1]), [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn old_entries_move_down_and_the_new_ones_are_not_doubled() {
        let mut cache = SignatureCache::default();
        cache.push(&[signature(1), signature(2)], &signature(3));
        cache.push(&[signature(2)], &signature(4));
        // Slot 2 held 1, which was not in the second message, so it moved on.
        assert_eq!(
            slots(&cache, &[4, 2, 3, 1]),
            [Some(0), Some(1), Some(2), Some(3)]
        );
    }

    #[test]
    fn the_oldest_falls_out_of_a_full_cache() {
        let mut cache = SignatureCache::default();
        let count = u8::try_from(CACHE_SLOTS).unwrap();
        for n in 0..=count {
            cache.push(&[], &signature(n));
        }
        assert_eq!(cache.pack(&signature(0)), None);
        assert_eq!(cache.pack(&signature(1)), Some(CACHE_SLOTS - 1));
        assert_eq!(cache.pack(&signature(count)), Some(0));
    }
}
