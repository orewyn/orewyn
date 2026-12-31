//! A relay on loopback that counts the TLS records of application data that
//! the dialler sends.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

/// The content type of a record of application data.
const APPLICATION_DATA: u8 = 23;

#[derive(Default)]
pub(crate) struct Relay {
    pub(crate) records: Arc<AtomicU32>,
}

impl Relay {
    /// An address that relays one connection to `to`.
    pub(crate) async fn to(&self, to: SocketAddr) -> std::io::Result<SocketAddr> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let records = Arc::clone(&self.records);
        tokio::spawn(relay(listener, to, records));
        Ok(addr)
    }
}

/// Passes one connection to `to`, counting what the dialler sends.
async fn relay(
    listener: TcpListener,
    to: SocketAddr,
    records: Arc<AtomicU32>,
) -> std::io::Result<()> {
    let (dialler, _) = listener.accept().await?;
    let server = TcpStream::connect(to).await?;
    let (mut from_dialler, mut to_dialler) = dialler.into_split();
    let (mut from_server, mut to_server) = server.into_split();
    tokio::spawn(async move { tokio::io::copy(&mut from_server, &mut to_dialler).await });
    loop {
        let mut header = [0_u8; 5];
        from_dialler.read_exact(&mut header).await?;
        let [kind, _, _, high, low] = header;
        let mut body = vec![0; usize::from(u16::from_be_bytes([high, low]))];
        from_dialler.read_exact(&mut body).await?;
        // Counted before it is passed on, so the receiver sees no message
        // whose record is not counted.
        if kind == APPLICATION_DATA {
            records.fetch_add(1, Ordering::SeqCst);
        }
        to_server.write_all(&header).await?;
        to_server.write_all(&body).await?;
    }
}
