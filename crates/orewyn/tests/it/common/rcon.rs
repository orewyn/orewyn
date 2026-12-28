//! The RCON client of the testclient, with the panics that a test wants.

use std::net::SocketAddr;
use std::ops::{Deref, DerefMut};

use orewyn::tools::testclient::Rcon as Client;
use tokio::net::TcpStream;

/// The config lines of an RCON listener that [`logged_in`] can use.
pub const CONFIG: &str = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";

/// An RCON client of an instance with [`CONFIG`], logged in.
pub async fn logged_in(instance: &orewyn::instance::Instance) -> Rcon {
    let mut client = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(client.login("eight888").await.unwrap());
    client
}

/// The packet type of a command.
pub const COMMAND: i32 = 2;

pub struct Rcon(Client);

impl Deref for Rcon {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.0
    }
}

impl DerefMut for Rcon {
    fn deref_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Rcon {
    pub async fn connect(addr: SocketAddr) -> Self {
        Self(Client::connect(addr).await.expect("RCON accepts"))
    }

    /// A client on a connection that the test opened itself.
    pub fn from(stream: TcpStream) -> Self {
        Self(Client::from(stream))
    }

    pub async fn run(&mut self, command: &str) -> String {
        self.command(command).await.expect("answered")
    }
}
