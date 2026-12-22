//! Reading NBT payloads without recursion: nesting uses an explicit stack,
//! so deep input cannot overflow the thread's stack.

#[allow(
    clippy::disallowed_types,
    reason = "only membership is tested, never iteration order"
)]
use std::collections::BTreeSet;

use super::mutf8::read_mutf8;
use super::{MAX_DEPTH, Nbt, NbtCompound, NbtList, tag};
use crate::codec::{Decode, reserve_for, take};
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

/// Reads the payload of a tag with type `id`.
pub(super) fn read_payload(id: u8, input: &mut &[u8]) -> DecodeResult<Nbt> {
    let mut stack: Vec<Open> = Vec::new();
    let mut started = start(id, input)?;
    loop {
        match started {
            Started::Opened(open) => {
                if stack.len() >= MAX_DEPTH {
                    return Err(DecodeError::new(DecodeErrorKind::NbtTooDeep));
                }
                stack.push(open);
            }
            Started::Done(value) => match stack.last_mut() {
                Some(parent) => parent.push(value),
                None => return Ok(value),
            },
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
                start(*element, input)?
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
                    *pending = Some(name);
                    start(child, input)?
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

fn start(id: u8, input: &mut &[u8]) -> DecodeResult<Started> {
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
            let items = Vec::with_capacity(reserve_for(len, input.len()));
            return Ok(Started::Opened(Open::List {
                element,
                remaining: len,
                items,
            }));
        }
        tag::COMPOUND => {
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
