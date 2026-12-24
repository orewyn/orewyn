//! The TCP listener and its connection limits.

mod incoming;

use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::net::TcpListener;

use crate::net::connection::ConnectionConfig;

pub use incoming::Incoming;

/// Connection limits.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Most open connections in total.
    pub max_connections: usize,
    /// Most open connections from one IP address.
    pub max_per_address: usize,
}

/// Whether a new connection is within the limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Admission {
    /// Within the limits.
    Accepted,
    /// Over a limit; the reason is for the client.
    Refused(&'static str),
}

#[derive(Default)]
struct Counts {
    total: usize,
    by_address: BTreeMap<IpAddr, usize>,
}

/// Accepts connections and counts them against the limits.
pub struct Listener {
    inner: TcpListener,
    counts: Arc<Mutex<Counts>>,
    limits: Limits,
    config: ConnectionConfig,
    balancers: Arc<[(IpAddr, u8)]>,
}

/// Holds a connection's place in the counts until it is dropped.
pub struct Permit {
    counts: Arc<Mutex<Counts>>,
    /// The client's address, once it is known.
    address: Option<IpAddr>,
}

impl Listener {
    /// Binds to `addr`.
    ///
    /// # Errors
    ///
    /// Fails if the address cannot be bound.
    pub async fn bind(
        addr: SocketAddr,
        limits: Limits,
        config: ConnectionConfig,
    ) -> io::Result<Self> {
        Ok(Self {
            inner: TcpListener::bind(addr).await?,
            counts: Arc::default(),
            limits,
            config,
            balancers: Arc::default(),
        })
    }

    /// Takes connections only from these networks, as `(base, prefix)`, and
    /// reads the client's address from the PROXY protocol header that each one
    /// starts with. None turns this off.
    #[must_use]
    pub fn behind(mut self, balancers: &[(IpAddr, u8)]) -> Self {
        self.balancers = balancers.into();
        self
    }

    /// The bound address (useful with port 0).
    ///
    /// # Errors
    ///
    /// Fails if the socket has no local address.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    /// Waits for the next connection and gives it a place in the total.
    /// [`Incoming::open`] learns who it is from. Cancel-safe.
    ///
    /// # Errors
    ///
    /// Fails if accepting fails.
    pub async fn accept(&self) -> io::Result<Incoming> {
        let (stream, peer) = self.inner.accept().await?;
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let full = counts.total >= self.limits.max_connections;
        counts.total = counts.total.saturating_add(1);
        drop(counts);
        Ok(Incoming {
            stream,
            peer,
            permit: Permit {
                counts: Arc::clone(&self.counts),
                address: None,
            },
            full,
            max_per_address: self.limits.max_per_address,
            config: self.config,
            balancers: Arc::clone(&self.balancers),
        })
    }
}

impl Permit {
    /// Counts the connection for `address`; whether that is within its share.
    fn claim(&mut self, address: IpAddr, max: usize) -> bool {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let held = counts.by_address.entry(address).or_default();
        let within = *held < max;
        *held = held.saturating_add(1);
        self.address = Some(address);
        within
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        counts.total = counts.total.saturating_sub(1);
        let Some(address) = self.address else { return };
        if let Some(n) = counts.by_address.get_mut(&address) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                counts.by_address.remove(&address);
            }
        }
    }
}
