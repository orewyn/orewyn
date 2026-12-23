//! RCON, the vanilla remote console
//! ([ADR 0252](../../../../docs/adr/0252-rcon-runs-the-command-registry.md)).
//! A wrong password closes the connection, and five of them from one address
//! refuse it for five minutes.

mod guard;
mod protocol;

use std::io;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use orewyn_model::EdgeLink;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use guard::Guard;
use protocol::{COMMAND, LOGIN, RESPONSE};

/// Most RCON connections at once.
const MAX_CONNECTIONS: usize = 16;
/// Time to send the password.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(10);
/// Time between two commands before the connection is closed.
const IDLE_TIMEOUT: Duration = Duration::from_mins(30);
/// Time for the kernel to run a command.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

struct Rcon {
    password: String,
    console: EdgeLink,
    guard: Guard,
    stop: CancellationToken,
}

/// Accepts RCON clients on `listener` until `stop` is cancelled.
pub(crate) async fn serve(
    listener: TcpListener,
    password: String,
    console: EdgeLink,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    let rcon = Arc::new(Rcon {
        password,
        console,
        guard: Guard::default(),
        stop: stop.clone(),
    });
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            () = stop.cancelled() => return,
        };
        let Ok((stream, peer)) = accepted else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        if rcon.guard.locked(peer.ip()) {
            continue;
        }
        let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
            continue;
        };
        let rcon = Arc::clone(&rcon);
        tasks.spawn(async move {
            if let Err(e) = rcon.client(stream, peer.ip()).await {
                tracing::debug!("RCON connection ended: {e}");
            }
            drop(slot);
        });
    }
}

impl Rcon {
    async fn next(
        &self,
        stream: &mut TcpStream,
        wait: Duration,
    ) -> io::Result<Option<protocol::Packet>> {
        tokio::select! {
            r = tokio::time::timeout(wait, protocol::read(stream)) => {
                r.map_err(io::Error::from)?.map(Some)
            }
            () = self.stop.cancelled() => Ok(None),
        }
    }

    /// Runs a line at operator level 4, as standard input does.
    async fn run(&self, line: String) -> String {
        let said = self.console.console_asked(line);
        match tokio::time::timeout(COMMAND_TIMEOUT, said).await {
            Ok(Ok(said)) => said,
            Ok(Err(_)) | Err(_) => "The instance did not answer".to_owned(),
        }
    }

    async fn client(&self, mut stream: TcpStream, address: IpAddr) -> io::Result<()> {
        let Some(login) = self.next(&mut stream, LOGIN_TIMEOUT).await? else {
            return Ok(());
        };
        // Checked again here: other connections may have failed meanwhile.
        let locked = self.guard.locked(address);
        if login.kind != LOGIN || locked || !same(&login.body, self.password.as_bytes()) {
            if !locked {
                self.guard.failed(address);
            }
            tracing::warn!(%address, "RCON login refused");
            return protocol::write(&mut stream, -1, COMMAND, "").await;
        }
        protocol::write(&mut stream, login.id, COMMAND, "").await?;
        while let Some(packet) = self.next(&mut stream, IDLE_TIMEOUT).await? {
            let answer = if packet.kind == COMMAND {
                let line = String::from_utf8_lossy(&packet.body);
                let name = line.split_whitespace().next().unwrap_or_default();
                tracing::info!(command = name, "RCON command");
                self.run(line.into_owned()).await
            } else {
                format!("Unknown request {:x}", packet.kind)
            };
            protocol::write(&mut stream, packet.id, RESPONSE, &answer).await?;
        }
        Ok(())
    }
}

/// Compares without stopping at the first difference, so that the time does
/// not tell how much of a password was right. The length is not hidden.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}
