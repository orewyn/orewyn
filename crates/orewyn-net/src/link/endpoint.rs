//! Opening links: the dialer, and the steps that the listener shares with it.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::BytesMut;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio_rustls::{TlsConnector, TlsStream};

use crate::net::link::connection::Link;
use crate::net::link::error::LinkError;
use crate::net::link::frame;
use crate::net::link::handshake::{self, MAX_HELLO, Reply, Versions};
use crate::net::link::identity::Identity;
use crate::net::link::limits::Limits;
use crate::net::link::name::{InstanceName, Peer, Role, dns_name};

/// Dials `addr` and opens a link to the instance `name` with `role`. The
/// certificate of the other side must be from this cluster's CA and name
/// exactly that instance. `versions` are this side's message versions.
///
/// # Errors
///
/// Fails if the other side cannot be reached, a certificate is refused, the
/// version ranges give no common version, the listener is full or time runs out.
pub async fn connect(
    addr: SocketAddr,
    identity: &Identity,
    name: &InstanceName,
    role: Role,
    versions: Versions,
    limits: Limits,
) -> Result<Link, LinkError> {
    let limits = limits.clamped();
    let open = async {
        let tcp = TcpStream::connect(addr).await?;
        tcp.set_nodelay(true)?;
        let server = ServerName::try_from(dns_name(name, role))
            .map_err(|_| LinkError::BadHandshake("bad instance name"))?;
        let connector = TlsConnector::from(Arc::clone(&identity.client));
        let mut tls = TlsStream::from(connector.connect(server, tcp).await?);
        identity.ca.check()?;
        let mut buf = BytesMut::new();
        write_hello(&mut tls, &handshake::encode_hello(versions)).await?;
        let answer = read_hello(&mut tls, &mut buf).await?;
        let reply = handshake::decode_reply(&answer)?;
        // Both sides work the version out from the same two ranges.
        let version = match reply {
            Reply::Accepted(theirs) => versions.negotiate(theirs).ok_or(LinkError::Version {
                ours: versions,
                theirs,
            })?,
            Reply::WrongVersion(theirs) => {
                return Err(LinkError::Version {
                    ours: versions,
                    theirs,
                });
            }
            Reply::Full => return Err(LinkError::Full),
        };
        let peer = peer_of(&tls)?;
        Ok(Link::start(tls, buf, peer, version, limits, None))
    };
    within(limits.handshake_timeout, open).await
}

pub(super) async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, LinkError>>,
) -> Result<T, LinkError> {
    tokio::time::timeout(limit, work)
        .await
        .map_err(|_| LinkError::Timeout("handshake"))?
}

pub(super) fn peer_of(tls: &TlsStream<TcpStream>) -> Result<Peer, LinkError> {
    let (_, connection) = tls.get_ref();
    let cert = connection
        .peer_certificates()
        .and_then(<[_]>::first)
        .ok_or_else(|| LinkError::PeerRefused("no certificate".to_owned()))?;
    Peer::from_certificate(cert)
}

pub(super) async fn write_hello(
    tls: &mut (impl AsyncWrite + Unpin),
    hello: &[u8],
) -> Result<(), LinkError> {
    let bytes = [frame::header(hello.len()).as_slice(), hello].concat();
    tls.write_all(&bytes).await?;
    tls.flush().await?;
    Ok(())
}

pub(super) async fn read_hello(
    tls: &mut (impl AsyncRead + Unpin),
    buf: &mut BytesMut,
) -> Result<Vec<u8>, LinkError> {
    loop {
        if let Some(hello) = frame::decode(buf, MAX_HELLO)? {
            return Ok(hello);
        }
        if tls.read_buf(buf).await? == 0 {
            return Err(LinkError::Closed);
        }
    }
}
