//! The TCP listener and its connection limits.

use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::net::TcpListener;

use crate::net::connection::{Connection, ConnectionConfig};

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
}

/// Holds a connection's place in the counts until it is dropped.
pub struct Permit {
    counts: Arc<Mutex<Counts>>,
    address: IpAddr,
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
        })
    }

    /// The bound address (useful with port 0).
    ///
    /// # Errors
    ///
    /// Fails if the socket has no local address.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.inner.local_addr()
    }

    /// Waits for the next connection. A connection over a limit is still
    /// returned, with [`Admission::Refused`], so the caller can tell the
    /// client why before closing it. Cancel-safe.
    ///
    /// # Errors
    ///
    /// Fails if accepting fails.
    pub async fn accept(&self) -> io::Result<(Connection, Permit, Admission)> {
        let (stream, peer) = self.inner.accept().await?;
        let address = peer.ip();
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let from_address = counts.by_address.get(&address).copied().unwrap_or(0);
        let admission = if counts.total >= self.limits.max_connections {
            Admission::Refused("The server is full of connections. Try again later.")
        } else if from_address >= self.limits.max_per_address {
            Admission::Refused("Too many connections from your address.")
        } else {
            Admission::Accepted
        };
        counts.total = counts.total.saturating_add(1);
        counts
            .by_address
            .insert(address, from_address.saturating_add(1));
        drop(counts);
        let permit = Permit {
            counts: Arc::clone(&self.counts),
            address,
        };
        Ok((
            Connection::new(stream, peer, self.config),
            permit,
            admission,
        ))
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        counts.total = counts.total.saturating_sub(1);
        if let Some(n) = counts.by_address.get_mut(&self.address) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                counts.by_address.remove(&self.address);
            }
        }
    }
}
