//! The way from the relay to the database server.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use orewyn_model::clock::{Clock, sleep};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpStream, UnixStream};

use super::io_error;
use super::pass::Limit;
use super::postgres::Tls;
use crate::error::Error;

/// The wait before the next try, when a server is not up yet or the host has
/// no free file.
pub(super) const RETRY: Duration = Duration::from_millis(100);

pub(super) trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}

impl<S: AsyncRead + AsyncWrite + Send + Unpin> Stream for S {}

/// Where the database server listens.
pub(super) enum Address {
    Tcp(String, u16),
    Unix(PathBuf),
}

impl Address {
    /// `host` may be an IPv6 address in brackets, as in a URL.
    pub(super) fn tcp(host: &str, port: u16) -> Self {
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        Self::Tcp(bare.to_owned(), port)
    }
}

pub(super) enum Server {
    /// TLS runs from the driver to the server: `MySQL` logs in another way
    /// without it, so the relay cannot take it over.
    MySql(Address),
    /// TLS runs from the relay to the server.
    Postgres(Address, Tls),
}

impl Server {
    pub(super) fn limit(&self) -> Limit {
        match self {
            Self::MySql(_) => Limit::answer(),
            Self::Postgres(..) => Limit::message(),
        }
    }

    pub(super) async fn connect(
        &self,
        timeout: Duration,
        clock: &dyn Clock,
    ) -> Result<Box<dyn Stream>, Error> {
        let (Self::MySql(address) | Self::Postgres(address, _)) = self;
        match address {
            Address::Tcp(host, port) => {
                let connect = || TcpStream::connect((host.as_str(), *port));
                let stream = patient(connect, timeout, clock).await.map_err(io_error)?;
                stream.set_nodelay(true).map_err(io_error)?;
                match self {
                    Self::MySql(_) => Ok(Box::new(stream)),
                    Self::Postgres(_, tls) => tls.upgrade(stream).await,
                }
            }
            Address::Unix(path) => {
                let connect = || UnixStream::connect(path);
                let stream = patient(connect, timeout, clock).await.map_err(io_error)?;
                match self {
                    Self::MySql(_) => Ok(Box::new(stream)),
                    Self::Postgres(_, tls) => tls.upgrade(stream).await,
                }
            }
        }
    }
}

/// Tries again while the server refuses, as the pool of the driver does when
/// it connects by itself: a database can start after the instance.
async fn patient<S, F>(
    connect: impl Fn() -> F,
    timeout: Duration,
    clock: &dyn Clock,
) -> io::Result<S>
where
    F: Future<Output = io::Result<S>>,
{
    let started = clock.now();
    loop {
        match connect().await {
            Err(e)
                if e.kind() == io::ErrorKind::ConnectionRefused
                    && clock.since(started) < timeout => {}
            done => return done,
        }
        sleep(RETRY).await;
    }
}
