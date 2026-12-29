//! Which messages a client has seen, as the server checks what the client
//! says it saw.

use std::collections::VecDeque;

use super::Signature;

/// How many messages a client acknowledges at once.
pub const WINDOW: usize = 20;

/// The most messages a client may leave unacknowledged. The caller
/// disconnects a client that goes over.
pub const MAX_TRACKED: usize = 4096;

/// Why an acknowledgement is refused. Vanilla disconnects the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LastSeenError {
    /// The window moved back, or past what was sent.
    #[error("the acknowledged offset is out of range")]
    Offset,
    /// A message is acknowledged that the client cannot have, or one it
    /// acknowledged before is dropped.
    #[error("the acknowledged messages do not fit what was sent")]
    Acknowledged,
    /// The client computed its checksum over other messages.
    #[error("the checksum of the acknowledged messages is wrong")]
    Checksum,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    signature: Signature,
    pending: bool,
}

/// The messages sent to one client that its window can still name.
#[derive(Debug, Clone)]
pub struct LastSeen {
    tracked: VecDeque<Option<Entry>>,
    last_pending: Option<Signature>,
}

impl Default for LastSeen {
    fn default() -> Self {
        Self {
            tracked: std::iter::repeat_n(None, WINDOW).collect(),
            last_pending: None,
        }
    }
}

impl LastSeen {
    /// Notes a signed message that was sent to the client, and gives how many
    /// are tracked: more than [`MAX_TRACKED`] ends the connection.
    pub fn add_pending(&mut self, signature: &Signature) -> usize {
        if self.last_pending.as_ref() != Some(signature) {
            self.tracked.push_back(Some(Entry {
                signature: *signature,
                pending: true,
            }));
            self.last_pending = Some(*signature);
        }
        self.tracked.len()
    }

    /// Moves the window `offset` messages on.
    ///
    /// # Errors
    ///
    /// Fails if the window would move back or past the messages sent.
    pub fn apply_offset(&mut self, offset: i32) -> Result<(), LastSeenError> {
        let most = self.tracked.len().saturating_sub(WINDOW);
        let offset = usize::try_from(offset).map_err(|_| LastSeenError::Offset)?;
        if offset > most {
            return Err(LastSeenError::Offset);
        }
        self.tracked.drain(..offset);
        Ok(())
    }

    /// Applies the acknowledgement that comes with a message: `acknowledged`
    /// is a set of [`WINDOW`] bits, the lowest first. Gives the signatures
    /// the client saw, which its message is signed over. A `checksum` of 0
    /// is not checked.
    ///
    /// # Errors
    ///
    /// Fails if the acknowledgement does not fit what was sent.
    pub fn apply_update(
        &mut self,
        offset: i32,
        acknowledged: [u8; 3],
        checksum: i8,
    ) -> Result<Vec<Signature>, LastSeenError> {
        self.apply_offset(offset)?;
        let [low, middle, high] = acknowledged;
        let bits = u32::from_le_bytes([low, middle, high, 0]);
        if bits >> WINDOW != 0 {
            return Err(LastSeenError::Acknowledged);
        }
        let mut seen = Vec::new();
        for (i, entry) in self.tracked.iter_mut().take(WINDOW).enumerate() {
            if bits >> i & 1 == 1 {
                let entry = entry.as_mut().ok_or(LastSeenError::Acknowledged)?;
                entry.pending = false;
                seen.push(entry.signature);
            } else if entry.is_some_and(|e| !e.pending) {
                return Err(LastSeenError::Acknowledged);
            } else {
                *entry = None;
            }
        }
        if checksum != 0 && checksum != self::checksum(&seen) {
            return Err(LastSeenError::Checksum);
        }
        Ok(seen)
    }
}

/// The checksum of the acknowledged signatures, as Java hashes them. It is
/// never 0, which stands for no checksum.
#[must_use]
pub fn checksum(signatures: &[Signature]) -> i8 {
    let step = |hash: i32, value: i32| hash.wrapping_mul(31).wrapping_add(value);
    let hash = signatures.iter().fold(1, |hash, signature| {
        // `Arrays.hashCode` over Java's signed bytes.
        let one = signature
            .iter()
            .fold(1, |h, byte| step(h, i32::from(byte.cast_signed())));
        step(hash, one)
    });
    let [low, ..] = hash.to_le_bytes();
    match low.cast_signed() {
        0 => 1,
        byte => byte,
    }
}

#[cfg(test)]
mod tests;
