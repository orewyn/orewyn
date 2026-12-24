//! Relative entity moves: one delta, or steps along a path.

use crate::protocol::codec::{Decode, Encode, read_varint, write_len};
use crate::protocol::error::{DecodeError, DecodeResult};

/// A change of position in 1/4096 blocks per axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Delta {
    /// The x change.
    pub x: i16,
    /// The y change.
    pub y: i16,
    /// The z change.
    pub z: i16,
}

/// One step of a stepped move: a delta and when it happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeltaStep {
    /// Ticks after the move starts.
    pub ticks: i32,
    /// The change from the step before.
    pub delta: Delta,
}

/// How an entity moved.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Movement {
    /// One straight move.
    Linear(Delta),
    /// Steps along a path; there is at least one.
    Stepped {
        /// Whether the first step starts at once.
        start_immediately: bool,
        /// The steps.
        steps: Vec<DeltaStep>,
    },
}

/// A move and whether the entity is on the ground. On the wire: a VarInt
/// with the on-ground bit and the step count above it, then a delta, or a
/// start flag and the steps.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MoveDelta {
    /// Whether the entity is on the ground.
    pub on_ground: bool,
    /// The move. A stepped move with no steps is sent as a linear zero move.
    pub movement: Movement,
}

/// The smallest step on the wire: a one-byte VarInt and three shorts.
const MIN_STEP_BYTES: usize = 7;

impl Encode for Delta {
    fn encode(&self, out: &mut Vec<u8>) {
        self.x.encode(out);
        self.y.encode(out);
        self.z.encode(out);
    }
}

impl Decode for Delta {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        Ok(Self {
            x: i16::decode(input)?,
            y: i16::decode(input)?,
            z: i16::decode(input)?,
        })
    }
}

impl Encode for MoveDelta {
    fn encode(&self, out: &mut Vec<u8>) {
        let ground = usize::from(self.on_ground);
        match &self.movement {
            Movement::Stepped {
                start_immediately,
                steps,
            } if !steps.is_empty() => {
                write_len(out, steps.len().saturating_mul(2) | ground);
                start_immediately.encode(out);
                for step in steps {
                    crate::protocol::write_varint(out, step.ticks);
                    step.delta.encode(out);
                }
            }
            Movement::Linear(delta) => {
                write_len(out, ground);
                delta.encode(out);
            }
            Movement::Stepped { .. } => {
                write_len(out, ground);
                Delta::default().encode(out);
            }
        }
    }
}

impl Decode for MoveDelta {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let properties = read_varint(input)?;
        let on_ground = properties & 1 != 0;
        let count = usize::try_from(properties >> 1)
            .map_err(|_| DecodeError::invalid("step count", properties))?;
        if count == 0 {
            let movement = Movement::Linear(Delta::decode(input)?);
            return Ok(Self {
                on_ground,
                movement,
            });
        }
        let start_immediately = bool::decode(input)?;
        let max = input.len() / MIN_STEP_BYTES;
        if count > max {
            return Err(DecodeError::too_long("move steps", count, max));
        }
        let mut steps = Vec::with_capacity(count);
        for _ in 0..count {
            let ticks = read_varint(input)?;
            steps.push(DeltaStep {
                ticks,
                delta: Delta::decode(input)?,
            });
        }
        Ok(Self {
            on_ground,
            movement: Movement::Stepped {
                start_immediately,
                steps,
            },
        })
    }
}
