//! The codec check: a received frame decodes, and encodes again to the
//! same bytes.

use crate::protocol::generated::{configuration, login, play, status};
use crate::protocol::{DecodeResult, State, read_varint};

/// Decodes a clientbound body of `state` and encodes it again.
fn re_encode(state: State, id: i32, body: &[u8]) -> DecodeResult<(Vec<u8>, &'static str)> {
    let mut out = Vec::new();
    macro_rules! encode {
        ($state:ident) => {{
            let p = $state::Clientbound::decode(id, body)?;
            p.encode_body(&mut out);
            p.name()
        }};
    }
    let name = match state {
        State::Status => encode!(status),
        State::Login => encode!(login),
        State::Configuration => encode!(configuration),
        _ => encode!(play),
    };
    Ok((out, name))
}

/// Checks one clientbound frame (packet ID and body) received in `state`.
/// Returns the packet's name, or a description of what failed.
///
/// # Errors
///
/// Fails if the frame does not decode, or encodes to different bytes.
pub fn check_frame(state: State, payload: &[u8]) -> Result<&'static str, String> {
    let mut body = payload;
    let id = read_varint(&mut body).map_err(|e| e.to_string())?;
    let (again, name) =
        re_encode(state, id, body).map_err(|e| format!("{state:?} {id:#04x}: {e}"))?;
    if again == body {
        Ok(name)
    } else {
        Err(format!("{state:?} {name} encodes to different bytes"))
    }
}
