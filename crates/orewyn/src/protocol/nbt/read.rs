//! Reading NBT payloads without recursion: nesting uses an explicit stack,
//! so deep input cannot overflow the thread's stack.

#[allow(
    clippy::disallowed_types,
    reason = "only membership is tested, never iteration order"
)]
use std::collections::BTreeSet;

use super::mutf8::read_mutf8;
use super::{MAX_DEPTH, Nbt, NbtCompound, NbtList, tag};
use crate::protocol::codec::{Decode, reserve_for, take};
use crate::protocol::error::{DecodeError, DecodeErrorKind, DecodeResult};

/// A list or compound that is being read.
enum Open {
    List {
        element: u8,
        remaining: usize,
        items: Vec<Nbt>,
    },
    Compound {
        entries: Vec<(String, Nbt)>,
        names: BTreeSet<String>,
        pending: Option<String>,
    },
}

impl Open {
    fn close(self) -> Nbt {
        match self {
            Self::List { element, items, .. } => Nbt::List(NbtList { element, items }),
            Self::Compound { entries, .. } => Nbt::Compound(NbtCompound(entries)),
        }
    }

    /// Adds a finished child value.
    fn push(&mut self, value: Nbt) {
        match self {
            Self::List { items, .. } => items.push(value),
            Self::Compound {
                entries, pending, ..
            } => {
                if let Some(name) = pending.take() {
                    entries.push((name, value));
                }
            }
        }
    }
}

/// The result of starting to read one payload.
enum Started {
    Done(Nbt),
    Opened(Open),
}

/// The memory that one NBT value from the network may take, as vanilla counts it.
pub(super) const NETWORK_BUDGET: usize = 2 * 1024 * 1024;

/// What is left of a budget. The costs are those of vanilla's `NbtAccounter`:
/// an estimate of the memory that a value takes once it is decoded.
struct Budget(usize);

impl Budget {
    fn charge(&mut self, cost: usize) -> DecodeResult<()> {
        self.0 = self
            .0
            .checked_sub(cost)
            .ok_or_else(|| DecodeError::new(DecodeErrorKind::NbtTooBig))?;
        Ok(())
    }

    fn value(&mut self, value: &Nbt) -> DecodeResult<()> {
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

/// Reads the payload of a tag from the network, within its memory budget.
pub(super) fn network(id: u8, input: &mut &[u8]) -> DecodeResult<Nbt> {
    read_payload(id, input, Budget(NETWORK_BUDGET))
}

/// Reads the payload of a tag from a file that the instance trusts.
pub(super) fn trusted(id: u8, input: &mut &[u8]) -> DecodeResult<Nbt> {
    read_payload(id, input, Budget(usize::MAX))
}

fn read_payload(id: u8, input: &mut &[u8], mut budget: Budget) -> DecodeResult<Nbt> {
    let mut stack: Vec<Open> = Vec::new();
    let mut started = start(id, input, &mut budget)?;
    loop {
        match started {
            Started::Opened(open) => {
                if stack.len() >= MAX_DEPTH {
                    return Err(DecodeError::new(DecodeErrorKind::NbtTooDeep));
                }
                stack.push(open);
            }
            Started::Done(value) => {
                budget.value(&value)?;
                match stack.last_mut() {
                    Some(parent) => parent.push(value),
                    None => return Ok(value),
                }
            }
        }
        // Read the next child of the innermost open tag, or close it.
        let Some(top) = stack.last_mut() else {
            return Err(DecodeError::malformed("NBT", "unbalanced nesting"));
        };
        started = match top {
            Open::List {
                element, remaining, ..
            } if *remaining > 0 => {
                *remaining = remaining.saturating_sub(1);
                start(*element, input, &mut budget)?
            }
            Open::Compound { names, pending, .. } => {
                let child = u8::decode(input)?;
                if child == tag::END {
                    close_top(&mut stack)?
                } else {
                    let name = read_mutf8(input)?;
                    if !names.insert(name.clone()) {
                        return Err(DecodeError::malformed("NBT compound", "duplicate name"));
                    }
                    budget.charge(64usize.saturating_add(name.len().saturating_mul(2)))?;
                    *pending = Some(name);
                    start(child, input, &mut budget)?
                }
            }
            Open::List { .. } => close_top(&mut stack)?,
        };
    }
}

fn close_top(stack: &mut Vec<Open>) -> DecodeResult<Started> {
    let open = stack
        .pop()
        .ok_or_else(|| DecodeError::malformed("NBT", "unbalanced nesting"))?;
    Ok(Started::Done(open.close()))
}

fn start(id: u8, input: &mut &[u8], budget: &mut Budget) -> DecodeResult<Started> {
    let value = match id {
        tag::BYTE => Nbt::Byte(i8::decode(input)?),
        tag::SHORT => Nbt::Short(i16::decode(input)?),
        tag::INT => Nbt::Int(i32::decode(input)?),
        tag::LONG => Nbt::Long(i64::decode(input)?),
        tag::FLOAT => Nbt::Float(f32::decode(input)?),
        tag::DOUBLE => Nbt::Double(f64::decode(input)?),
        tag::BYTE_ARRAY => {
            let len = read_array_len(input, 1)?;
            Nbt::ByteArray(take(input, len)?.iter().map(|b| b.cast_signed()).collect())
        }
        tag::STRING => Nbt::String(read_mutf8(input)?),
        tag::INT_ARRAY => Nbt::IntArray(read_numbers(input, i32::decode)?),
        tag::LONG_ARRAY => Nbt::LongArray(read_numbers(input, i64::decode)?),
        tag::LIST => {
            let element = u8::decode(input)?;
            let len = read_array_len(input, 0)?;
            if element == tag::END && len > 0 {
                return Err(DecodeError::malformed(
                    "NBT list",
                    "non-empty list of end tags",
                ));
            }
            // Before the list is allocated.
            budget.charge(36usize.saturating_add(len.saturating_mul(4)))?;
            let items = Vec::with_capacity(reserve_for(len, input.len()));
            return Ok(Started::Opened(Open::List {
                element,
                remaining: len,
                items,
            }));
        }
        tag::COMPOUND => {
            budget.charge(48)?;
            return Ok(Started::Opened(Open::Compound {
                entries: Vec::new(),
                names: BTreeSet::new(),
                pending: None,
            }));
        }
        other => return Err(DecodeError::invalid("NBT tag type", other)),
    };
    Ok(Started::Done(value))
}

fn read_numbers<T>(
    input: &mut &[u8],
    read: fn(&mut &[u8]) -> DecodeResult<T>,
) -> DecodeResult<Vec<T>> {
    let len = read_array_len(input, size_of::<T>())?;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        out.push(read(input)?);
    }
    Ok(out)
}

fn read_array_len(input: &mut &[u8], element_size: usize) -> DecodeResult<usize> {
    let raw = i32::decode(input)?;
    let len = usize::try_from(raw)
        .map_err(|_| DecodeError::new(DecodeErrorKind::NegativeLength(raw.into())))?;
    if len.saturating_mul(element_size) > input.len() {
        return Err(DecodeError::end(
            len.saturating_mul(element_size).saturating_sub(input.len()),
        ));
    }
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A compound of one list of `count` empty compounds: one input byte for each.
    fn many(count: i32) -> Vec<u8> {
        let mut out = vec![tag::COMPOUND, tag::LIST, 0, 1, b'l', tag::COMPOUND];
        out.extend_from_slice(&count.to_be_bytes());
        out.resize(
            out.len() + usize::try_from(count).unwrap_or(0) + 1,
            tag::END,
        );
        out
    }

    #[test]
    fn network_nbt_over_two_mebibytes_of_memory_is_refused() {
        assert!(NbtCompound::decode(&mut many(1_000).as_slice()).is_ok());
        let big = many(100_000);
        let refused = NbtCompound::decode(&mut big.as_slice()).map_err(|e| e.kind().clone());
        assert_eq!(refused.err(), Some(DecodeErrorKind::NbtTooBig));
        assert!(NbtCompound::decode_stored(&mut big.as_slice()).is_ok());
    }
}
