//! Accepting links.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use bytes::BytesMut;
use tokio::io::AsyncWriteExt as _;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_rustls::{TlsAcceptor, TlsStream};

use crate::net::link::connection::Link;
use crate::net::link::endpoint::{peer_of, read_hello, within, write_hello};
use crate::net::link::error::LinkError;
use crate::net::link::handshake::{self, Reply, Versions};
use crate::net::link::identity::Identity;
use crate::net::link::limits::Limits;
use crate::net::link::name::Role;
use crate::net::link::validity::CaDates;
use crate::net::places::{Place, Places};

/// Accepts links from instances with one of the accepted roles.
pub struct Listener {
    tcp: TcpListener,
    acceptor: TlsAcceptor,
    ca: CaDates,
    accept: Vec<Role>,
    versions: Versions,
    limits: Limits,
    pending: Arc<Semaphore>,
    shares: Arc<Places>,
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
            ca: identity.ca,
            accept: accept.to_vec(),
            versions,
            limits,
            pending: Arc::new(Semaphore::new(limits.max_pending)),
            shares: Places::new(limits.max_pending, limits.max_pending_per_address),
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
    /// [`Limits::max_pending`] handshakes run. A connection over its address's
    /// share of them ([`Limits::max_pending_per_address`]) is closed here.
    /// Cancel-safe.
    ///
    /// # Errors
    ///
    /// Fails if accepting fails.
    pub async fn accept(&self) -> io::Result<Incoming> {
        let pending = Arc::clone(&self.pending)
            .acquire_owned()
            .await
            .map_err(io::Error::other)?;
        loop {
            let (tcp, address) = self.tcp.accept().await?;
            let Some(place) = self.shares.take(address.ip()) else {
                continue;
            };
            return Ok(Incoming {
                tcp,
                address,
                acceptor: self.acceptor.clone(),
                ca: self.ca,
                accept: self.accept.clone(),
                versions: self.versions,
                limits: self.limits,
                open: Arc::clone(&self.open),
                _place: place,
                _pending: pending,
            });
        }
    }
}

/// A connection that has not shown a certificate yet.
pub struct Incoming {
    tcp: TcpStream,
    address: SocketAddr,
    acceptor: TlsAcceptor,
    ca: CaDates,
    accept: Vec<Role>,
    versions: Versions,
    limits: Limits,
    open: Arc<Semaphore>,
    // Dropped before `_pending`, so a free place never finds its share taken.
    _place: Place,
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
            self.ca.check()?;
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
