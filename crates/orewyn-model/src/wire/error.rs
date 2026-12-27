//! The decode error.

use std::fmt;

/// Why decoding failed, and where.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[must_use]
pub struct DecodeError {
    kind: DecodeErrorKind,
    /// Field path from the outermost type, innermost last.
    path: Vec<&'static str>,
}

/// What went wrong while decoding.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeErrorKind {
    /// The input ended while `needed` more bytes were expected.
    UnexpectedEnd {
        /// Bytes still needed.
        needed: usize,
    },
    /// A VarInt or VarLong was longer than its maximum length.
    VarIntTooLong,
    /// A length was over its limit.
    TooLong {
        /// What the length measures.
        what: &'static str,
        /// The length read.
        len: u64,
        /// The limit.
        max: u64,
    },
    /// A length was negative.
    NegativeLength(i64),
    /// A string was not valid UTF-8 (or modified UTF-8 in NBT).
    InvalidUtf8,
    /// A value was not one of the allowed values.
    InvalidValue {
        /// The type being decoded.
        what: &'static str,
        /// The value read.
        value: i64,
    },
    /// A value was malformed.
    Malformed {
        /// The type being decoded.
        what: &'static str,
        /// Why it is malformed.
        reason: &'static str,
    },
    /// NBT nested deeper than the limit.
    NbtTooDeep,
    /// NBT from the network that would take more than its memory budget.
    NbtTooBig,
    /// Bytes were left after the packet.
    TrailingBytes(usize),
    /// No packet has this ID in this state and direction.
    UnknownPacket {
        /// The protocol state.
        state: &'static str,
        /// `clientbound` or `serverbound`.
        direction: &'static str,
        /// The packet ID read.
        id: i32,
    },
}

impl DecodeError {
    /// Makes an error of this kind.
    pub const fn new(kind: DecodeErrorKind) -> Self {
        Self {
            kind,
            path: Vec::new(),
        }
    }

    /// The kind of error.
    #[must_use]
    pub const fn kind(&self) -> &DecodeErrorKind {
        &self.kind
    }

    /// Adds the name of the field or type that contained the error.
    pub fn within(mut self, name: &'static str) -> Self {
        self.path.push(name);
        self
    }

    pub(crate) const fn end(needed: usize) -> Self {
        Self::new(DecodeErrorKind::UnexpectedEnd { needed })
    }

    /// A `what` of `len` that is longer than `max`.
    pub fn too_long(what: &'static str, len: impl TryInto<u64>, max: impl TryInto<u64>) -> Self {
        Self::new(DecodeErrorKind::TooLong {
            what,
            len: len.try_into().unwrap_or(u64::MAX),
            max: max.try_into().unwrap_or(u64::MAX),
        })
    }

    /// An invalid value of a type.
    pub fn invalid(what: &'static str, value: impl Into<i64>) -> Self {
        Self::new(DecodeErrorKind::InvalidValue {
            what,
            value: value.into(),
        })
    }

    /// A malformed value of a type.
    pub const fn malformed(what: &'static str, reason: &'static str) -> Self {
        Self::new(DecodeErrorKind::Malformed { what, reason })
    }
}

impl fmt::Display for DecodeErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd { needed } => {
                write!(f, "input ended, {needed} more bytes expected")
            }
            Self::VarIntTooLong => write!(f, "VarInt is too long"),
            Self::TooLong { what, len, max } => {
                write!(f, "{what} length {len} is over the limit {max}")
            }
            Self::NegativeLength(len) => write!(f, "negative length {len}"),
            Self::InvalidUtf8 => write!(f, "string is not valid UTF-8"),
            Self::InvalidValue { what, value } => write!(f, "{value} is not a valid {what}"),
            Self::Malformed { what, reason } => write!(f, "malformed {what}: {reason}"),
            Self::NbtTooDeep => write!(f, "NBT nests too deeply"),
            Self::NbtTooBig => f.write_str("NBT over its size budget"),
            Self::TrailingBytes(n) => write!(f, "{n} bytes left after the packet"),
            Self::UnknownPacket {
                state,
                direction,
                id,
            } => {
                write!(
                    f,
                    "no {direction} packet with ID {id:#04x} in state {state}"
                )
            }
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)?;
        if !self.path.is_empty() {
            let path: Vec<&str> = self.path.iter().rev().copied().collect();
            write!(f, " (in {})", path.join("."))?;
        }
        Ok(())
    }
}

/// The result of a decode.
pub type DecodeResult<T> = Result<T, DecodeError>;
