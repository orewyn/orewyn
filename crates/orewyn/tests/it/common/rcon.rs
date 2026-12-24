//! A small RCON client, written from the protocol and not from the server's
//! code.

use std::io;
use std::net::SocketAddr;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

/// Packet types.
pub const LOGIN: i32 = 3;
pub const COMMAND: i32 = 2;

pub struct Rcon(TcpStream);

impl Rcon {
    pub async fn connect(addr: SocketAddr) -> Self {
        Self(TcpStream::connect(addr).await.expect("RCON accepts"))
    }

    /// A client on a connection that the test opened itself.
    pub fn from(stream: TcpStream) -> Self {
        Self(stream)
    }

    pub async fn send(&mut self, id: i32, kind: i32, text: &str) -> io::Result<()> {
        let mut out = Vec::new();
        let length = i32::try_from(text.len() + 10).expect("short text");
        for n in [length, id, kind] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out.extend_from_slice(text.as_bytes());
        out.extend_from_slice(&[0, 0]);
        self.0.write_all(&out).await
    }

    pub async fn recv(&mut self) -> io::Result<(i32, i32, String)> {
        let length = usize::try_from(self.0.read_i32_le().await?).expect("length");
        let id = self.0.read_i32_le().await?;
        let kind = self.0.read_i32_le().await?;
        let mut body = vec![0; length - 8];
        self.0.read_exact(&mut body).await?;
        body.truncate(length - 10);
        Ok((id, kind, String::from_utf8(body).expect("utf-8")))
    }

    /// Whether the server accepted the password.
    pub async fn login(&mut self, password: &str) -> io::Result<bool> {
        self.send(7, LOGIN, password).await?;
        let (id, kind, _) = self.recv().await?;
        assert_eq!(kind, COMMAND, "the answer to a login");
        Ok(id == 7)
    }

    pub async fn run(&mut self, command: &str) -> String {
        self.send(8, COMMAND, command).await.expect("sent");
        let (id, kind, text) = self.recv().await.expect("answered");
        assert_eq!((id, kind), (8, 0));
        text
    }

    /// Whether the server closed the connection.
    pub async fn closed(&mut self) -> bool {
        matches!(self.0.read(&mut [0; 1]).await, Ok(0) | Err(_))
    }
}
