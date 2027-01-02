//! Reading NBT payloads without recursion: nesting uses an explicit stack,
//! so deep input cannot overflow the thread's stack.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

mod budget;

use budget::{Budget, NETWORK_BUDGET, STORED_BUDGET};

use super::mutf8::read_mutf8;
use super::{MAX_DEPTH, Nbt, NbtCompound, NbtList, reserve_for, tag, take, take_array};
use crate::error::{DecodeError, DecodeErrorKind, DecodeResult};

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

/// Reads the payload of a tag from the network, within its memory budget.
///
/// # Errors
///
/// Fails if the input is malformed or the value goes over a limit.
pub fn read_network(id: u8, input: &mut &[u8]) -> DecodeResult<Nbt> {
    read_payload(id, input, Budget(NETWORK_BUDGET))
}

/// Reads the payload of a stored tag, within its memory budget: the admin installs files
/// that others made.
pub(super) fn stored(id: u8, input: &mut &[u8]) -> DecodeResult<Nbt> {
    read_payload(id, input, Budget(STORED_BUDGET))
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
            Open::Compound {
                entries,
                names,
                pending,
            } => {
                let [child] = take_array::<1>(input)?;
                if child == tag::END {
                    close_top(&mut stack)?
                } else {
                    let name = read_mutf8(input)?;
                    if !is_new(&name, entries, names) {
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

/// The entries from which a compound keeps a set of its names. Most hold fewer, and a search
/// along them costs less than a copy of each name.
const NAMES_IN_SET: usize = 32;

/// Whether no entry has `name`. A large compound keeps a set, so that a hostile one of many
/// names takes no quadratic time.
fn is_new(name: &str, entries: &[(String, Nbt)], names: &mut BTreeSet<String>) -> bool {
    if entries.len() < NAMES_IN_SET {
        return entries.iter().all(|(earlier, _)| earlier != name);
    }
    if names.is_empty() {
        names.extend(entries.iter().map(|(earlier, _)| earlier.clone()));
    }
    names.insert(name.into())
}

fn close_top(stack: &mut Vec<Open>) -> DecodeResult<Started> {
    let open = stack
        .pop()
        .ok_or_else(|| DecodeError::malformed("NBT", "unbalanced nesting"))?;
    Ok(Started::Done(open.close()))
}

fn start(id: u8, input: &mut &[u8], budget: &mut Budget) -> DecodeResult<Started> {
    let value = match id {
        tag::BYTE => Nbt::Byte(i8::from_be_bytes(take_array(input)?)),
        tag::SHORT => Nbt::Short(i16::from_be_bytes(take_array(input)?)),
        tag::INT => Nbt::Int(i32::from_be_bytes(take_array(input)?)),
        tag::LONG => Nbt::Long(i64::from_be_bytes(take_array(input)?)),
        tag::FLOAT => Nbt::Float(f32::from_be_bytes(take_array(input)?)),
        tag::DOUBLE => Nbt::Double(f64::from_be_bytes(take_array(input)?)),
        tag::BYTE_ARRAY => {
            let len = read_array_len(input, 1)?;
            Nbt::ByteArray(take(input, len)?.iter().map(|b| b.cast_signed()).collect())
        }
        tag::STRING => Nbt::String(read_mutf8(input)?),
        tag::INT_ARRAY => Nbt::IntArray(read_numbers(input, |i| {
            take_array(i).map(i32::from_be_bytes)
        })?),
        tag::LONG_ARRAY => Nbt::LongArray(read_numbers(input, |i| {
            take_array(i).map(i64::from_be_bytes)
        })?),
        tag::LIST => {
            let [element] = take_array::<1>(input)?;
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
    let raw = i32::from_be_bytes(take_array(input)?);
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
    use alloc::string::ToString;

    use super::*;
    use crate::write_string;

    /// A duplicate is found on both sides of the size where the set of names starts.
    #[test]
    fn a_duplicate_name_is_refused_in_a_compound_of_any_size() {
        for size in [1, NAMES_IN_SET - 1, NAMES_IN_SET, NAMES_IN_SET + 8] {
            for again in [0, size - 1] {
                let mut bytes = Vec::new();
                for name in (0..size).chain([again]) {
                    bytes.push(tag::BYTE);
                    write_string(&name.to_string(), &mut bytes);
                    bytes.push(0);
                }
                bytes.push(tag::END);
                let read = read_network(tag::COMPOUND, &mut bytes.as_slice());
                assert!(read.is_err(), "{size} entries, then {again} again");
            }
        }
    }
}
