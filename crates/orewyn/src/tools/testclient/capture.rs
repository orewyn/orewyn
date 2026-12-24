//! Recorded clientbound frames, and the capture file that holds them.
//!
//! A capture file is the bytes `OREWCAP1`, then one record per frame: the
//! state as one byte (0 handshake, 1 status, 2 login, 3 configuration,
//! 4 play), a VarInt length, and the frame's payload (packet ID and body),
//! after decompression and decryption.

use std::path::Path;

use crate::protocol::{State, read_varint, write_varint};

use crate::tools::testclient::error::ClientError;

const MAGIC: &[u8; 8] = b"OREWCAP1";

/// The largest frame payload a capture may hold, as the protocol allows.
const MAX_FRAME: usize = 8 * 1024 * 1024;

/// One clientbound frame, as received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    /// The state the client was in.
    pub state: State,
    /// The packet ID and body.
    pub payload: Vec<u8>,
}

const STATES: [State; 5] = [
    State::Handshake,
    State::Status,
    State::Login,
    State::Configuration,
    State::Play,
];

/// Writes `frames` to a capture file at `path`.
///
/// # Errors
///
/// Fails if the file cannot be written.
pub fn write_capture(path: &Path, frames: &[Captured]) -> Result<(), ClientError> {
    let mut out = MAGIC.to_vec();
    for f in frames {
        let state = STATES.iter().position(|s| *s == f.state).unwrap_or(0);
        out.push(u8::try_from(state).unwrap_or(0));
        write_varint(&mut out, i32::try_from(f.payload.len()).unwrap_or(i32::MAX));
        out.extend_from_slice(&f.payload);
    }
    Ok(std::fs::write(path, out)?)
}

/// Reads a capture file.
///
/// # Errors
///
/// Fails if the file cannot be read or is not a capture.
pub fn read_capture(path: &Path) -> Result<Vec<Captured>, ClientError> {
    let bytes = std::fs::read(path)?;
    let bad = |why: &str| ClientError::Unexpected(format!("{}: {why}", path.display()));
    let mut input = bytes
        .strip_prefix(MAGIC)
        .ok_or_else(|| bad("not a capture"))?;
    let mut frames = Vec::new();
    while let Some((&state, rest)) = input.split_first() {
        input = rest;
        let state = *STATES
            .get(usize::from(state))
            .ok_or_else(|| bad("bad state"))?;
        let len = usize::try_from(read_varint(&mut input)?).map_err(|_| bad("bad length"))?;
        if len > MAX_FRAME || len > input.len() {
            return Err(bad("frame past the end"));
        }
        let (payload, rest) = input.split_at(len);
        frames.push(Captured {
            state,
            payload: payload.to_vec(),
        });
        input = rest;
    }
    Ok(frames)
}
