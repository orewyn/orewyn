//! The memory that a decoded value may take.

use crate::Nbt;
use crate::error::{DecodeError, DecodeErrorKind, DecodeResult};

/// The memory that one NBT value from the network may take, as vanilla counts it.
pub(super) const NETWORK_BUDGET: usize = 2 * 1024 * 1024;

/// The memory that one NBT value from a file or from bytes the instance holds may take,
/// counted the same way. It is the quota of vanilla's `level.dat` reader
/// ([ADR-0527](../../../../docs/adr/ADR-0527-stored-nbt-has-a-memory-budget.md)).
pub(super) const STORED_BUDGET: usize = 100 * 1024 * 1024;

/// What is left of a budget. The costs are those of vanilla's `NbtAccounter`:
/// an estimate of the memory that a value takes once it is decoded.
pub(super) struct Budget(pub(super) usize);

impl Budget {
    pub(super) fn charge(&mut self, cost: usize) -> DecodeResult<()> {
        self.0 = self
            .0
            .checked_sub(cost)
            .ok_or_else(|| DecodeError::new(DecodeErrorKind::NbtTooBig))?;
        Ok(())
    }

    pub(super) fn value(&mut self, value: &Nbt) -> DecodeResult<()> {
        let array = |each: usize, len: usize| 24usize.saturating_add(each.saturating_mul(len));
        self.charge(match value {
            Nbt::Byte(_) => 9,
            Nbt::Short(_) => 10,
            Nbt::Int(_) | Nbt::Float(_) => 12,
            Nbt::Long(_) | Nbt::Double(_) => 16,
            Nbt::ByteArray(a) => array(1, a.len()),
            Nbt::IntArray(a) => array(4, a.len()),
            Nbt::LongArray(a) => array(8, a.len()),
            Nbt::String(s) => 36usize.saturating_add(s.len().saturating_mul(2)),
            // Charged when they open.
            Nbt::List(_) | Nbt::Compound(_) => 0,
        })
    }
}
