//! The TCP listener and its connection limits.

mod incoming;

use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::net::TcpListener;

use crate::net::address::network;
use crate::net::connection::ConnectionConfig;

pub use incoming::Incoming;

/// Most connections over their address's share that are kept at once, to be
/// told why. They take no place of [`Limits::max_connections`].
// ponytail: all addresses share these, so one can take the message from the
// others; give each address its own if that matters.
const REFUSALS: usize = 16;

/// Connection limits.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Most open connections in total.
    pub max_connections: usize,
    /// Most open connections from one IPv4 address or IPv6 `/64`.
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
    refusing: usize,
    by_network: BTreeMap<u128, usize>,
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
    /// The client's network, once it holds one of its places.
    network: Option<u128>,
    /// Whether the place is one of [`REFUSALS`], not one of the total.
    refused: bool,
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

    /// Waits for the next connection that there is room for. A socket over
    /// the total, or over its address's share with [`REFUSALS`] already held,
    /// is closed here. [`Incoming::open`] learns who the others are from.
    /// Cancel-safe.
    ///
    /// # Errors
    ///
    /// Fails if accepting fails.
    pub async fn accept(&self) -> io::Result<Incoming> {
        loop {
            let (stream, peer) = self.inner.accept().await?;
            let Some(mut permit) = Permit::take(&self.counts, self.limits.max_connections) else {
                continue;
            };
            // Behind a load balancer the client is named by the header.
            let direct = self.balancers.is_empty();
            if direct && !permit.claim(peer.ip(), self.limits.max_per_address) {
                continue;
            }
            return Ok(Incoming {
                stream,
                peer,
                permit,
                max_per_address: self.limits.max_per_address,
                config: self.config,
                balancers: Arc::clone(&self.balancers),
            });
        }
    }
}

impl Permit {
    /// A place in the total, if one is free.
    fn take(counts: &Arc<Mutex<Counts>>, max: usize) -> Option<Self> {
        let mut held = counts.lock().unwrap_or_else(PoisonError::into_inner);
        if held.total >= max {
            return None;
        }
        held.total = held.total.saturating_add(1);
        drop(held);
        Some(Self {
            counts: Arc::clone(counts),
            network: None,
            refused: false,
        })
    }

    /// Counts the connection for `address`. Over its share, the place in the
    /// total is given back for one of the [`REFUSALS`]; `false` if none is
    /// free, and the connection is to be closed.
    fn claim(&mut self, address: IpAddr, max: usize) -> bool {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let network = network(address);
        let held = counts.by_network.get(&network).copied().unwrap_or(0);
        if held < max {
            counts.by_network.insert(network, held.saturating_add(1));
            self.network = Some(network);
        } else if counts.refusing < REFUSALS {
            counts.refusing = counts.refusing.saturating_add(1);
            counts.total = counts.total.saturating_sub(1);
            self.refused = true;
        } else {
            return false;
        }
        true
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let held = if self.refused {
            &mut counts.refusing
        } else {
            &mut counts.total
        };
        *held = held.saturating_sub(1);
        let Some(network) = self.network else { return };
        if let Some(n) = counts.by_network.get_mut(&network) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                counts.by_network.remove(&network);
            }
        }
    }
}
