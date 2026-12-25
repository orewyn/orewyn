//! Opening links: the dialer and the listener.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::BytesMut;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_rustls::{TlsAcceptor, TlsConnector, TlsStream};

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

/// Accepts links from instances with one of the accepted roles.
pub struct Listener {
    tcp: TcpListener,
    acceptor: TlsAcceptor,
    accept: Vec<Role>,
    versions: Versions,
    limits: Limits,
    pending: Arc<Semaphore>,
    open: Arc<Semaphore>,
}

impl Listener {
    /// Binds `addr`. Only instances of this cluster with a role in `accept`
    /// get a link: a game instance passes `[Role::Proxy]`.
    ///
    /// # Errors
    ///
    /// Fails if the address cannot be bound.
    pub async fn bind(
        addr: SocketAddr,
        identity: &Identity,
        accept: &[Role],
        versions: Versions,
        limits: Limits,
    ) -> io::Result<Self> {
        let limits = limits.clamped();
        Ok(Self {
            tcp: TcpListener::bind(addr).await?,
            acceptor: TlsAcceptor::from(Arc::clone(&identity.server)),
            accept: accept.to_vec(),
            versions,
            limits,
            pending: Arc::new(Semaphore::new(limits.max_pending)),
            open: Arc::new(Semaphore::new(limits.max_links)),
        })
    }

    /// The bound address (useful with port 0).
    ///
    /// # Errors
    ///
    /// Fails if the socket has no local address.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.tcp.local_addr()
    }

    /// Waits for the next connection. Call [`Incoming::handshake`] in its own
    /// task, so that a slow peer does not hold up the others. Waits while
    /// [`Limits::max_pending`] handshakes run. Cancel-safe.
    ///
    /// # Errors
    ///
    /// Fails if accepting fails.
    pub async fn accept(&self) -> io::Result<Incoming> {
        let pending = Arc::clone(&self.pending)
            .acquire_owned()
            .await
            .map_err(io::Error::other)?;
        let (tcp, address) = self.tcp.accept().await?;
        Ok(Incoming {
            tcp,
            address,
            acceptor: self.acceptor.clone(),
            accept: self.accept.clone(),
            versions: self.versions,
            limits: self.limits,
            open: Arc::clone(&self.open),
            _pending: pending,
        })
    }
}

/// A connection that has not shown a certificate yet.
pub struct Incoming {
    tcp: TcpStream,
    address: SocketAddr,
    acceptor: TlsAcceptor,
    accept: Vec<Role>,
    versions: Versions,
    limits: Limits,
    open: Arc<Semaphore>,
    _pending: OwnedSemaphorePermit,
}

impl Incoming {
    /// The address the connection comes from.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// Checks the certificate and the version and opens the link.
    ///
    /// # Errors
    ///
    /// As [`connect`].
    pub async fn handshake(self) -> Result<Link, LinkError> {
        let timeout = self.limits.handshake_timeout;
        let open = async {
            self.tcp.set_nodelay(true)?;
            let mut tls = TlsStream::from(self.acceptor.accept(self.tcp).await?);
            let peer = peer_of(&tls)?;
            if !self.accept.contains(&peer.role) {
                return Err(LinkError::PeerRefused(format!(
                    "{} is a {} instance",
                    peer.name,
                    peer.role.as_str()
                )));
            }
            let mut buf = BytesMut::new();
            let theirs = handshake::decode_hello(&read_hello(&mut tls, &mut buf).await?)?;
            let permit = self.open.try_acquire_owned().ok();
            let ours = self.versions;
            let (reply, result) = match (ours.negotiate(theirs), permit) {
                (None, _) => (
                    Reply::WrongVersion(ours),
                    Err(LinkError::Version { ours, theirs }),
                ),
                (Some(_), None) => (Reply::Full, Err(LinkError::Full)),
                (Some(v), Some(permit)) => (Reply::Accepted(ours), Ok((v, permit))),
            };
            write_hello(&mut tls, &handshake::encode_reply(reply)).await?;
            match result {
                Ok((v, permit)) => Ok(Link::start(tls, buf, peer, v, self.limits, Some(permit))),
                Err(e) => {
                    // Let the refusal reach the dialer before the socket closes.
                    let _ = tls.shutdown().await;
                    Err(e)
                }
            }
        };
        within(timeout, open).await
    }
}

async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, LinkError>>,
) -> Result<T, LinkError> {
    tokio::time::timeout(limit, work)
        .await
        .map_err(|_| LinkError::Timeout("handshake"))?
}

fn peer_of(tls: &TlsStream<TcpStream>) -> Result<Peer, LinkError> {
    let (_, connection) = tls.get_ref();
    let cert = connection
        .peer_certificates()
        .and_then(<[_]>::first)
        .ok_or_else(|| LinkError::PeerRefused("no certificate".to_owned()))?;
    Peer::from_certificate(cert)
}

async fn write_hello(tls: &mut (impl AsyncWrite + Unpin), hello: &[u8]) -> Result<(), LinkError> {
    let bytes = [frame::header(hello.len()).as_slice(), hello].concat();
    tls.write_all(&bytes).await?;
    tls.flush().await?;
    Ok(())
}

async fn read_hello(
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
