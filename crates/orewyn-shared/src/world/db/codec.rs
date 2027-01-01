//! A small length-prefixed encoding, little endian.

use crate::world::{BlockPos, CartRow, CloudRow, LooseItemRow, NearMobRow, Rotation, Vec3};
use alloc::string::String;
use alloc::vec::Vec;

use super::records;
use super::{Migration, Output, Request, Sql, Statement, Value};

/// A type with a byte form.
pub trait Wire: Sized {
    /// Appends the bytes of `self`.
    fn put(&self, out: &mut Vec<u8>);
    /// Reads one value from the front of `input`. Returns `None` when the bytes are cut short or
    /// not this type.
    fn take(input: &mut &[u8]) -> Option<Self>;
}

/// The bytes of a value.
#[must_use]
pub fn encode<T: Wire>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    value.put(&mut out);
    out
}

/// The value that `bytes` hold, and nothing after it.
#[must_use]
pub fn decode<T: Wire>(mut bytes: &[u8]) -> Option<T> {
    let value = T::take(&mut bytes)?;
    bytes.is_empty().then_some(value)
}

fn bytes<'a>(input: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, rest) = input.split_at_checked(n)?;
    *input = rest;
    Some(head)
}

fn array<const N: usize>(input: &mut &[u8]) -> Option<[u8; N]> {
    bytes(input, N)?.try_into().ok()
}

fn put_len(len: usize, out: &mut Vec<u8>) {
    u32::try_from(len).unwrap_or(u32::MAX).put(out);
}

fn take_len(input: &mut &[u8]) -> Option<usize> {
    usize::try_from(u32::take(input)?).ok()
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
            fn take(input: &mut &[u8]) -> Option<Self> {
                array(input).map(Self::from_le_bytes)
            }
        }
    )*};
}
numbers!(u8, u32, u64, u128, i32, i64, f32, f64);

impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        u8::take(input).map(|v| v != 0)
    }
}

impl<T: Wire + Default, const N: usize> Wire for [T; N] {
    fn put(&self, out: &mut Vec<u8>) {
        for v in self {
            v.put(out);
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let mut all = core::array::from_fn(|_| T::default());
        for v in &mut all {
            *v = T::take(input)?;
        }
        Some(all)
    }
}

/// A position type travels as its array.
macro_rules! as_array {
    ($($t:ty: $a:ty),*) => {$(
        impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) {
                <$a>::from(*self).put(out);
            }
            fn take(input: &mut &[u8]) -> Option<Self> {
                <$a>::take(input).map(Self::from)
            }
        }
    )*};
}
as_array!(BlockPos: [i32; 3], Vec3: [f64; 3], Rotation: [f32; 2]);

impl<A: Wire, B: Wire> Wire for (A, B) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some((A::take(input)?, B::take(input)?))
    }
}

impl Wire for String {
    fn put(&self, out: &mut Vec<u8>) {
        put_len(self.len(), out);
        out.extend_from_slice(self.as_bytes());
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        let n = take_len(input)?;
        Self::from_utf8(bytes(input, n)?.to_vec()).ok()
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        put_len(self.len(), out);
        for item in self {
            item.put(out);
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        // No capacity from the length: it is not yet backed by bytes.
        (0..take_len(input)?).map(|_| T::take(input)).collect()
    }
}

impl<T: Wire> Wire for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            None => out.push(0),
            Some(v) => {
                out.push(1);
                v.put(out);
            }
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        match u8::take(input)? {
            0 => Some(None),
            1 => T::take(input).map(Some),
            _ => None,
        }
    }
}

impl<T: Wire, E: Wire> Wire for Result<T, E> {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Ok(v) => {
                out.push(0);
                v.put(out);
            }
            Err(e) => {
                out.push(1);
                e.put(out);
            }
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        match u8::take(input)? {
            0 => T::take(input).map(Ok),
            1 => E::take(input).map(Err),
            _ => None,
        }
    }
}

impl Wire for Value {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Null => out.push(0),
            Self::Bool(v) => out.extend_from_slice(&[1, u8::from(*v)]),
            Self::Int(v) => {
                out.push(2);
                v.put(out);
            }
            Self::Real(v) => {
                out.push(3);
                v.put(out);
            }
            Self::Text(v) => {
                out.push(4);
                v.put(out);
            }
            Self::Bytes(v) => {
                out.push(5);
                put_len(v.len(), out);
                out.extend_from_slice(v);
            }
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(match u8::take(input)? {
            0 => Self::Null,
            1 => Self::Bool(bool::take(input)?),
            2 => Self::Int(i64::take(input)?),
            3 => Self::Real(f64::take(input)?),
            4 => Self::Text(String::take(input)?),
            5 => {
                let n = take_len(input)?;
                Self::Bytes(bytes(input, n)?.to_vec())
            }
            _ => return None,
        })
    }
}

records! {
    Statement { sql, params, expect }
    Sql { any, sqlite, mysql, postgres }
    Migration { version, name, sql }
    Output { columns, rows, affected }
    LooseItemRow { uuid, position, item }
    CartRow { uuid, kind, position, velocity }
    CloudRow { uuid, position, radius, ticks_left, dragon_breath }
    NearMobRow { uuid, kind, position, items }
}

impl Wire for Request {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Batch(statements) => {
                out.push(0);
                statements.put(out);
            }
            Self::Migrate(migrations) => {
                out.push(1);
                migrations.put(out);
            }
        }
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        match u8::take(input)? {
            0 => Wire::take(input).map(Self::Batch),
            1 => Wire::take(input).map(Self::Migrate),
            _ => None,
        }
    }
}
