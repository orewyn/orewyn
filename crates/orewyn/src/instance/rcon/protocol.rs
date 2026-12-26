//! The vanilla RCON packets: a little-endian length, request ID and type, the
//! text, and two zero bytes.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};

/// Log in; the answer has the type [`COMMAND`].
pub(super) const LOGIN: i32 = 3;
/// Run a command.
pub(super) const COMMAND: i32 = 2;
/// The answer to a command.
pub(super) const RESPONSE: i32 = 0;

/// Most text bytes in one packet, in either direction.
const MAX_BODY: usize = 4096;
/// The ID, the type and the two zero bytes.
const OVERHEAD: usize = 10;

pub(in crate::instance) struct Packet {
    pub id: i32,
    pub kind: i32,
    pub body: Vec<u8>,
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_owned())
}

/// Reads one packet. A length outside the limits is an error before any
/// memory is reserved for it.
pub(in crate::instance) async fn read(from: &mut (impl AsyncRead + Unpin)) -> io::Result<Packet> {
    let length = usize::try_from(from.read_i32_le().await?).map_err(|_| invalid("length"))?;
    if !(OVERHEAD..=MAX_BODY + OVERHEAD).contains(&length) {
        return Err(invalid("length"));
    }
    let id = from.read_i32_le().await?;
    let kind = from.read_i32_le().await?;
    let mut body = vec![0; length - 8];
    from.read_exact(&mut body).await?;
    if body.split_off(length - OVERHEAD) != [0, 0] {
        return Err(invalid("the text does not end with two zero bytes"));
    }
    Ok(Packet { id, kind, body })
}

/// Writes `text` as one packet, or several when it is long.
pub(super) async fn write(
    to: &mut (impl AsyncWrite + Unpin),
    id: i32,
    kind: i32,
    text: &str,
) -> io::Result<()> {
    let mut rest = text;
    loop {
        let mut end = rest.len().min(MAX_BODY);
        while !rest.is_char_boundary(end) {
            end -= 1;
        }
        let (part, tail) = rest.split_at(end);
        let length = i32::try_from(part.len() + OVERHEAD).map_err(|_| invalid("length"))?;
        let mut out = Vec::with_capacity(part.len() + OVERHEAD + 4);
        for n in [length, id, kind] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out.extend_from_slice(part.as_bytes());
        out.extend_from_slice(&[0, 0]);
        to.write_all(&out).await?;
        rest = tail;
        if rest.is_empty() {
            return to.flush().await;
        }
    }
}
