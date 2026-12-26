//! A connection between being accepted and knowing whom it is from.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

use super::{Admission, Permit};
use crate::net::address::within;
use crate::net::connection::{Connection, ConnectionConfig};
use crate::net::proxy_protocol::{Header, parse};

/// An accepted socket, not yet read from.
pub struct Incoming {
    pub(super) stream: TcpStream,
    pub(super) peer: SocketAddr,
    pub(super) permit: Permit,
    pub(super) max_per_address: usize,
    pub(super) config: ConnectionConfig,
    pub(super) balancers: Arc<[(IpAddr, u8)]>,
}

impl Incoming {
    /// The address of the other end of the socket: the client, or the load
    /// balancer in front of this listener.
    #[must_use]
    pub const fn peer(&self) -> SocketAddr {
        self.peer
    }

    /// The connection, with the client's address as its peer. Behind a load
    /// balancer this waits for the header, so give it a time limit. A
    /// connection over its address's share is still returned, with
    /// [`Admission::Refused`], so the caller can tell the client why before
    /// closing it.
    ///
    /// # Errors
    ///
    /// Behind a load balancer, fails if the other end is not a balancer or
    /// does not start with a PROXY protocol header, and if the client is over
    /// its share with no room left to tell it.
    pub async fn open(mut self) -> io::Result<(Connection, Permit, Admission)> {
        let mut client = self.peer;
        if !self.balancers.is_empty() {
            if !self.balancers.iter().any(|n| within(client.ip(), *n)) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "not in proxy-protocol-trusted",
                ));
            }
            if let Some(named) = header(&mut self.stream).await? {
                client = SocketAddr::new(named.ip().to_canonical(), named.port());
            }
        }
        if !self.balancers.is_empty() && !self.permit.claim(client.ip(), self.max_per_address) {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionRefused,
                "too many connections from the address",
            ));
        }
        let admission = if self.permit.refused {
            Admission::Refused("Too many connections from your address.")
        } else {
            Admission::Accepted
        };
        let connection = Connection::new(self.stream, client, self.config);
        Ok((connection, self.permit, admission))
    }
}

/// Reads exactly the header, so that the client's bytes stay in the socket.
async fn header(stream: &mut TcpStream) -> io::Result<Option<SocketAddr>> {
    let mut bytes = Vec::new();
    loop {
        match parse(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))? {
            Header::Need(length) => {
                let have = bytes.len();
                bytes.resize(length, 0);
                if let Some(rest) = bytes.get_mut(have..) {
                    stream.read_exact(rest).await?;
                }
            }
            Header::Done(source) => return Ok(source),
        }
    }
}
