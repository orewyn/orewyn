//! The bytes of a cluster call (`host:cluster/services`): the plain values that cross it, and
//! its answer ([ADR-0455](../../../../docs/adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).
//! A handle means something on one instance only, so there is no value for one.
//!
//! A value is one tag byte and its bytes, numbers little-endian, a text or a list after its
//! length as four bytes. Arguments are the values one after another. An answer is the byte 0
//! and a value, or the number of a [`ClusterError`] and its text.

use crate::world::prelude::*;

/// One argument or result of a cluster call: a WIT type that means the same everywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plain {
    /// No value (`result<_, string>`).
    Unit,
    /// `bool`.
    Bool(bool),
    /// `u8`.
    U8(u8),
    /// `u16`.
    U16(u16),
    /// `u32`.
    U32(u32),
    /// `u64`.
    U64(u64),
    /// `s32`.
    S32(i32),
    /// `s64`.
    S64(i64),
    /// `string`.
    Str(String),
    /// `list<u8>`.
    Bytes(Vec<u8>),
}

/// Why a cluster call has no result.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClusterError {
    /// The call never left: there is no link to the service instance, or too many calls wait.
    /// The provider did not run it.
    #[error("the service instance is unavailable: {0}")]
    Unavailable(String),
    /// The link ended before the answer. It is possible that the provider ran the call.
    #[error("the answer was lost: {0}")]
    Lost(String),
    /// The service instance does not take the call: no plugin there provides the contract or
    /// the function, or the values do not fit.
    #[error("refused: {0}")]
    Refused(String),
    /// The provider returned an error, or trapped.
    #[error("{0}")]
    Failed(String),
}

/// What a cluster call ended with.
pub type ClusterAnswer = Result<Plain, ClusterError>;

impl Plain {
    fn encode_into(&self, out: &mut Vec<u8>) {
        let (tag, bytes): (u8, &[u8]) = match self {
            Self::Unit => (0, &[]),
            Self::Bool(b) => (1, &[u8::from(*b)]),
            Self::U8(n) => (2, &[*n]),
            Self::U16(n) => (3, &n.to_le_bytes()),
            Self::U32(n) => (4, &n.to_le_bytes()),
            Self::U64(n) => (5, &n.to_le_bytes()),
            Self::S32(n) => (6, &n.to_le_bytes()),
            Self::S64(n) => (7, &n.to_le_bytes()),
            Self::Str(s) => return sized(out, 8, s.as_bytes()),
            Self::Bytes(b) => return sized(out, 9, b),
        };
        out.push(tag);
        out.extend_from_slice(bytes);
    }

    /// Takes one value off the front of `bytes`.
    fn decode_from(bytes: &mut &[u8]) -> Option<Self> {
        Some(match take::<1>(bytes)?[0] {
            0 => Self::Unit,
            1 => Self::Bool(match take::<1>(bytes)?[0] {
                0 => false,
                1 => true,
                _ => return None,
            }),
            2 => Self::U8(take::<1>(bytes)?[0]),
            3 => Self::U16(u16::from_le_bytes(take(bytes)?)),
            4 => Self::U32(u32::from_le_bytes(take(bytes)?)),
            5 => Self::U64(u64::from_le_bytes(take(bytes)?)),
            6 => Self::S32(i32::from_le_bytes(take(bytes)?)),
            7 => Self::S64(i64::from_le_bytes(take(bytes)?)),
            8 => Self::Str(String::from_utf8(block(bytes)?.to_vec()).ok()?),
            9 => Self::Bytes(block(bytes)?.to_vec()),
            _ => return None,
        })
    }
}

fn sized(out: &mut Vec<u8>, tag: u8, bytes: &[u8]) {
    out.push(tag);
    // A value this long is over every limit, and reads back as broken.
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(bytes);
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*head)
}

fn block<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let length = usize::try_from(u32::from_le_bytes(take(bytes)?)).ok()?;
    let (head, rest) = bytes.split_at_checked(length)?;
    *bytes = rest;
    Some(head)
}

/// The arguments of a call as bytes.
#[must_use]
pub fn encode_args(args: &[Plain]) -> Vec<u8> {
    let mut out = Vec::new();
    for arg in args {
        arg.encode_into(&mut out);
    }
    out
}

/// The arguments that `bytes` hold. `None` is when they are not some.
#[must_use]
pub fn decode_args(mut bytes: &[u8]) -> Option<Vec<Plain>> {
    let mut args = Vec::new();
    while !bytes.is_empty() {
        args.push(Plain::decode_from(&mut bytes)?);
    }
    Some(args)
}

/// An answer as bytes.
#[must_use]
pub fn encode_answer(answer: &ClusterAnswer) -> Vec<u8> {
    let mut out = Vec::new();
    let (tag, why) = match answer {
        Ok(value) => {
            out.push(0);
            value.encode_into(&mut out);
            return out;
        }
        Err(ClusterError::Unavailable(why)) => (1, why),
        Err(ClusterError::Lost(why)) => (2, why),
        Err(ClusterError::Refused(why)) => (3, why),
        Err(ClusterError::Failed(why)) => (4, why),
    };
    out.push(tag);
    out.extend_from_slice(why.as_bytes());
    out
}

/// The answer that `bytes` hold. `None` is when they are not one.
#[must_use]
pub fn decode_answer(bytes: &[u8]) -> Option<ClusterAnswer> {
    let (tag, mut rest) = bytes.split_first()?;
    if *tag == 0 {
        let value = Plain::decode_from(&mut rest)?;
        return rest.is_empty().then_some(Ok(value));
    }
    let why = core::str::from_utf8(rest).ok()?.to_string();
    Some(Err(match tag {
        1 => ClusterError::Unavailable(why),
        2 => ClusterError::Lost(why),
        3 => ClusterError::Refused(why),
        4 => ClusterError::Failed(why),
        _ => return None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_and_answers_survive_their_bytes() {
        let args = vec![
            Plain::Unit,
            Plain::Bool(true),
            Plain::U8(1),
            Plain::U16(2),
            Plain::U32(3),
            Plain::U64(u64::MAX),
            Plain::S32(-5),
            Plain::S64(i64::MIN),
            Plain::Str("well".to_string()),
            Plain::Bytes(Vec::from([1, 2])),
        ];
        assert_eq!(decode_args(&encode_args(&args)), Some(args));
        for answer in [
            Ok(Plain::U64(7)),
            Err(ClusterError::Unavailable("a".to_string())),
            Err(ClusterError::Lost("b".to_string())),
            Err(ClusterError::Refused("c".to_string())),
            Err(ClusterError::Failed("d".to_string())),
        ] {
            assert_eq!(decode_answer(&encode_answer(&answer)), Some(answer));
        }
    }

    #[test]
    fn broken_bytes_are_no_values() {
        for bytes in [
            &[8, 9, 0, 0, 0, b'a'][..],
            &[1, 2],
            &[5, 0],
            &[10],
            &[9, 255, 255, 255, 255],
        ] {
            assert_eq!(decode_args(bytes), None, "{bytes:?}");
        }
        assert_eq!(decode_answer(&[0, 0, 0]), None);
        assert_eq!(decode_answer(&[9]), None);
    }
}
