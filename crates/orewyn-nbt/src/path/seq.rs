//! Lists and the three arrays as one kind of sequence.

use crate::{Nbt, NbtList};

/// How many elements, if the tag is a list or an array.
pub(super) fn len(value: &Nbt) -> Option<usize> {
    match value {
        Nbt::List(list) => Some(list.items.len()),
        Nbt::ByteArray(a) => Some(a.len()),
        Nbt::IntArray(a) => Some(a.len()),
        Nbt::LongArray(a) => Some(a.len()),
        _ => None,
    }
}

/// Where an index points; a negative one counts from the end.
pub(super) fn position(value: &Nbt, index: i32) -> Option<usize> {
    let len = len(value)?;
    let offset = usize::try_from(index.unsigned_abs()).ok()?;
    let at = if index < 0 {
        len.checked_sub(offset)?
    } else {
        offset
    };
    (at < len).then_some(at)
}

/// A copy of one element.
pub(super) fn item(value: &Nbt, at: usize) -> Option<Nbt> {
    match value {
        Nbt::List(list) => list.items.get(at).cloned(),
        Nbt::ByteArray(a) => a.get(at).copied().map(Nbt::Byte),
        Nbt::IntArray(a) => a.get(at).copied().map(Nbt::Int),
        Nbt::LongArray(a) => a.get(at).copied().map(Nbt::Long),
        _ => None,
    }
}

/// A number as an array stores it: vanilla rounds down, then drops the high bits.
#[allow(
    clippy::cast_possible_truncation,
    reason = "vanilla narrows numbers this way"
)]
fn number(value: &Nbt) -> Option<i64> {
    match value {
        Nbt::Byte(v) => Some((*v).into()),
        Nbt::Short(v) => Some((*v).into()),
        Nbt::Int(v) => Some((*v).into()),
        Nbt::Long(v) => Some(*v),
        Nbt::Float(v) => Some(libm::floorf(*v) as i64),
        Nbt::Double(v) => Some(libm::floor(*v) as i64),
        _ => None,
    }
}

fn put<T>(slot: Option<&mut T>, value: Option<T>) -> bool {
    slot.zip(value).map(|(slot, value)| *slot = value).is_some()
}

/// Replaces one element; `false` if the sequence cannot hold the value.
#[allow(
    clippy::cast_possible_truncation,
    reason = "vanilla narrows numbers this way"
)]
pub(super) fn replace(sequence: &mut Nbt, at: usize, value: &Nbt) -> bool {
    match sequence {
        Nbt::List(list) => {
            let fits = list.element == value.id();
            put(list.items.get_mut(at), fits.then(|| value.clone()))
        }
        Nbt::ByteArray(a) => put(a.get_mut(at), number(value).map(|n| n as i8)),
        Nbt::IntArray(a) => put(a.get_mut(at), number(value).map(|n| n as i32)),
        Nbt::LongArray(a) => put(a.get_mut(at), number(value)),
        _ => false,
    }
}

/// Adds an element at the end; `false` if the sequence cannot hold the value.
#[allow(
    clippy::cast_possible_truncation,
    reason = "vanilla narrows numbers this way"
)]
pub(super) fn push(sequence: &mut Nbt, value: &Nbt) -> bool {
    match sequence {
        Nbt::List(list) => {
            if list.items.is_empty() {
                list.element = value.id();
            }
            let fits = list.element == value.id();
            if fits {
                list.items.push(value.clone());
            }
            fits
        }
        Nbt::ByteArray(a) => number(value).map(|n| a.push(n as i8)).is_some(),
        Nbt::IntArray(a) => number(value).map(|n| a.push(n as i32)).is_some(),
        Nbt::LongArray(a) => number(value).map(|n| a.push(n)).is_some(),
        _ => false,
    }
}

/// Moves the last element before the one at `at`.
fn shift<T>(items: &mut [T], at: usize) {
    if let Some(tail) = items.get_mut(at..) {
        tail.rotate_right(1);
    }
}

/// Puts an element before the one at `at`, which is at most the length; `false` if the
/// sequence cannot hold the value.
pub(super) fn insert(sequence: &mut Nbt, at: usize, value: &Nbt) -> bool {
    if !push(sequence, value) {
        return false;
    }
    match sequence {
        Nbt::List(list) => shift(&mut list.items, at),
        Nbt::ByteArray(a) => shift(a, at),
        Nbt::IntArray(a) => shift(a, at),
        Nbt::LongArray(a) => shift(a, at),
        _ => {}
    }
    true
}

/// Keeps the elements for which `keep` holds; returns how many went.
pub(super) fn retain(
    sequence: &mut Nbt,
    mut keep: impl FnMut(usize, Option<&Nbt>) -> bool,
) -> usize {
    let before = len(sequence).unwrap_or_default();
    let mut at = 0;
    let mut next = |item: Option<&Nbt>| {
        at += 1;
        keep(at - 1, item)
    };
    match sequence {
        Nbt::List(list) => {
            list.items.retain(|item| next(Some(item)));
            if list.items.is_empty() {
                *list = NbtList::default();
            }
        }
        Nbt::ByteArray(a) => a.retain(|_| next(None)),
        Nbt::IntArray(a) => a.retain(|_| next(None)),
        Nbt::LongArray(a) => a.retain(|_| next(None)),
        _ => {}
    }
    before - len(sequence).unwrap_or_default()
}
