//! A small RCON client, written from the protocol and not from the server's
//! code.

use std::io;
use std::net::SocketAddr;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

/// The packet type of a login.
const LOGIN: i32 = 3;
/// The packet type of a command, and of the answer to a login.
const COMMAND: i32 = 2;

/// A connection to the RCON port of an instance.
#[derive(Debug)]
pub struct Rcon(TcpStream);

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

impl Rcon {
    /// Connects.
    ///
    /// # Errors
    ///
    /// Fails if the port does not accept.
    pub async fn connect(addr: SocketAddr) -> io::Result<Self> {
        Ok(Self(TcpStream::connect(addr).await?))
    }

    /// A client on a connection that the caller opened.
    #[must_use]
    pub const fn from(stream: TcpStream) -> Self {
        Self(stream)
    }

    /// Sends one packet.
    ///
    /// # Errors
    ///
    /// Fails if the text is too long or the write fails.
    pub async fn send(&mut self, id: i32, kind: i32, text: &str) -> io::Result<()> {
        let mut out = Vec::new();
        let length = i32::try_from(text.len() + 10).map_err(|_| bad("text too long"))?;
        for n in [length, id, kind] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out.extend_from_slice(text.as_bytes());
        out.extend_from_slice(&[0, 0]);
        self.0.write_all(&out).await
    }

    /// Reads one packet: its ID, type and text.
    ///
    /// # Errors
    ///
    /// Fails if the connection ends or the packet is not RCON.
    pub async fn recv(&mut self) -> io::Result<(i32, i32, String)> {
        let length = usize::try_from(self.0.read_i32_le().await?).map_err(|_| bad("length"))?;
        let id = self.0.read_i32_le().await?;
        let kind = self.0.read_i32_le().await?;
        let mut body = vec![0; length.checked_sub(8).ok_or_else(|| bad("length"))?];
        self.0.read_exact(&mut body).await?;
        body.truncate(body.len().saturating_sub(2));
        let text = String::from_utf8(body).map_err(|_| bad("not UTF-8"))?;
        Ok((id, kind, text))
    }

    /// Whether the server accepted the password.
    ///
    /// # Errors
    ///
    /// Fails if the exchange fails.
    pub async fn login(&mut self, password: &str) -> io::Result<bool> {
        self.send(7, LOGIN, password).await?;
        let (id, kind, _) = self.recv().await?;
        Ok(id == 7 && kind == COMMAND)
    }

    /// Runs a command and returns what it says.
    ///
    /// # Errors
    ///
    /// Fails if the exchange fails or the answer is not to this command.
    pub async fn command(&mut self, command: &str) -> io::Result<String> {
        self.send(8, COMMAND, command).await?;
        match self.recv().await? {
            (8, 0, text) => Ok(text),
            _ => Err(bad("not the answer to the command")),
        }
    }

    /// Whether the server closed the connection.
    pub async fn closed(&mut self) -> bool {
        matches!(self.0.read(&mut [0; 1]).await, Ok(0) | Err(_))
    }
}
