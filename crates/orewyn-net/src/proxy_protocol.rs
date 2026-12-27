//! The PROXY protocol header, versions 1 and 2, that a TCP load balancer sends
//! first on a connection to name the client's address
//! ([specification](https://www.haproxy.org/download/3.2/doc/proxy-protocol.txt),
//! [ADR-0337](../../docs/adr/ADR-0337-proxy-protocol-from-trusted-addresses.md)).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

/// The longest version 1 line, with its CR LF.
const V1_MAX: usize = 107;
/// The first bytes of a version 2 header.
const V2_SIGNATURE: &[u8; 12] = b"\r\n\r\n\0\r\nQUIT\n";
/// The signature, the version and command, the family and the length.
const V2_FIXED: usize = 16;
/// The longest address block with its extensions that is read in version 2.
const V2_MAX_BODY: usize = 2048;

/// What the bytes read so far say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Header {
    /// The header is longer: read until there are this many bytes.
    Need(usize),
    /// The header is complete. It names the client, or no one: the balancer
    /// speaks for itself (a health check), so its own address stands.
    Done(Option<SocketAddr>),
}

/// The bytes are not a PROXY protocol header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a PROXY protocol header")]
pub struct Invalid;

/// Parses the start of a connection. [`Header::Need`] never asks for a byte
/// past the header, so the caller reads exactly the header.
///
/// # Errors
///
/// Fails if no header starts with these bytes.
pub fn parse(bytes: &[u8]) -> Result<Header, Invalid> {
    match bytes.first() {
        None => Ok(Header::Need(1)),
        Some(b'P') => v1(bytes),
        Some(b'\r') => v2(bytes),
        Some(_) => Err(Invalid),
    }
}

fn v1(bytes: &[u8]) -> Result<Header, Invalid> {
    let start = bytes.len().min(6);
    if bytes.get(..start) != b"PROXY ".get(..start) {
        return Err(Invalid);
    }
    let Some(line) = bytes.strip_suffix(b"\r\n") else {
        return if bytes.len() < V1_MAX {
            Ok(Header::Need(bytes.len() + 1))
        } else {
            Err(Invalid)
        };
    };
    let line = std::str::from_utf8(line).map_err(|_| Invalid)?;
    let mut words = line.split(' ').skip(1);
    let v4 = match words.next() {
        Some("TCP4") => true,
        Some("TCP6") => false,
        // The rest of an `UNKNOWN` line is ignored.
        Some("UNKNOWN") => return Ok(Header::Done(None)),
        _ => return Err(Invalid),
    };
    let mut next = || words.next().ok_or(Invalid);
    let address = |word: &str| -> Result<IpAddr, Invalid> {
        let ip: IpAddr = word.parse().map_err(|_| Invalid)?;
        (ip.is_ipv4() == v4).then_some(ip).ok_or(Invalid)
    };
    let port = |word: &str| -> Result<u16, Invalid> { word.parse().map_err(|_| Invalid) };
    let source = address(next()?)?;
    address(next()?)?;
    let source_port = port(next()?)?;
    port(next()?)?;
    if words.next().is_some() {
        return Err(Invalid);
    }
    Ok(Header::Done(Some(SocketAddr::new(source, source_port))))
}

fn v2(bytes: &[u8]) -> Result<Header, Invalid> {
    let start = bytes.len().min(V2_SIGNATURE.len());
    if bytes.get(..start) != V2_SIGNATURE.get(..start) {
        return Err(Invalid);
    }
    let Some((fixed, body)) = bytes.split_first_chunk::<V2_FIXED>() else {
        return Ok(Header::Need(V2_FIXED));
    };
    let [.., command, family, high, low] = *fixed;
    let length = usize::from(u16::from_be_bytes([high, low]));
    if length > V2_MAX_BODY || !matches!(command, 0x20 | 0x21) {
        return Err(Invalid);
    }
    let Some(body) = body.get(..length) else {
        return Ok(Header::Need(V2_FIXED + length));
    };
    // `LOCAL`, and `PROXY` of an unspecified family.
    if command == 0x20 || family == 0x00 {
        return Ok(Header::Done(None));
    }
    let source = match family {
        0x11 => v2_source::<4, 12>(body, |ip| Ipv4Addr::from(ip).into()),
        0x21 => v2_source::<16, 36>(body, |ip| Ipv6Addr::from(ip).into()),
        // Only TCP reaches this listener.
        _ => None,
    };
    source.map(|s| Header::Done(Some(s))).ok_or(Invalid)
}

/// The source of an address block of `BLOCK` bytes: two addresses of `N`
/// bytes, then two ports.
fn v2_source<const N: usize, const BLOCK: usize>(
    body: &[u8],
    ip: fn([u8; N]) -> IpAddr,
) -> Option<SocketAddr> {
    let block = body.get(..BLOCK)?;
    let address = block.first_chunk::<N>()?;
    let port = block.get(2 * N..)?.first_chunk::<2>()?;
    Some(SocketAddr::new(ip(*address), u16::from_be_bytes(*port)))
}

#[cfg(test)]
mod tests;
