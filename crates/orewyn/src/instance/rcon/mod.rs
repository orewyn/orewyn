//! RCON, the vanilla remote console
//! ([ADR-0179](../../../../docs/adr/ADR-0179-rcon-runs-the-command-registry.md)).
//! A wrong password closes the connection, and five of them from one address
//! refuse it for five minutes, or from loopback slow the next answers
//! ([ADR-0536](../../../../docs/adr/ADR-0536-loopback-is-never-locked-out.md)).
//! One address has a share of the connections that have not sent the password
//! ([ADR-0405](../../../../docs/adr/ADR-0405-one-address-has-a-share-of-the-rcon-places.md)).

pub(super) mod protocol;

use crate::clock::{self, Clock};
use crate::instance::admin::accept;
use std::io;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use crate::model::EdgeLink;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::instance::guard::{Guard, same};
use crate::net::places::{Place, Places};
use protocol::{COMMAND, LOGIN, RESPONSE};

/// Most RCON connections at once.
const MAX_CONNECTIONS: usize = 16;
/// Most of them that one address holds before it has sent the password.
const MAX_PENDING_PER_ADDRESS: usize = 4;
/// Time to send the password.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(10);
/// Time between two commands before the connection is closed.
const IDLE_TIMEOUT: Duration = Duration::from_mins(30);
/// Time for the kernel to run a command.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
/// Time for a client to take an answer. One that stops reading would else
/// keep its place for good.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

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
    clock: Arc<dyn Clock>,
    console: EdgeLink,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    let rcon = Arc::new(Rcon {
        password,
        console,
        guard: Guard::new(clock),
        stop: stop.clone(),
    });
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let pending = Places::new(MAX_CONNECTIONS, MAX_PENDING_PER_ADDRESS);
    while let Some((stream, peer)) = accept(&listener, &stop).await {
        if rcon.guard.locked(peer.ip()) {
            continue;
        }
        let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
            continue;
        };
        let Some(place) = pending.take(peer.ip()) else {
            continue;
        };
        let rcon = Arc::clone(&rcon);
        tasks.spawn(async move {
            if let Err(e) = rcon.client(stream, peer.ip(), place).await {
                tracing::debug!(exception.message = %e, "RCON connection ended");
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

    /// Writes an answer, for at most [`WRITE_TIMEOUT`].
    async fn answer(
        &self,
        stream: &mut TcpStream,
        id: i32,
        kind: i32,
        text: &str,
    ) -> io::Result<()> {
        let write = protocol::write(stream, id, kind, text);
        tokio::select! {
            // The write goes first: `stop` still gets its answer.
            biased;
            r = tokio::time::timeout(WRITE_TIMEOUT, write) => r?,
            () = self.stop.cancelled() => Err(io::Error::other("the instance stops")),
        }
    }

    /// Runs a line at operator level 4, as standard input does.
    async fn run(&self, line: String) -> String {
        // `save-all` answers when everything is written, which may take minutes.
        let word = line.trim_start_matches('/').split_whitespace().next();
        let timeout = if word == Some("save-all") {
            Duration::MAX
        } else {
            COMMAND_TIMEOUT
        };
        let said = self.console.rcon(line);
        match tokio::time::timeout(timeout, said).await {
            Ok(Ok(said)) => said,
            Ok(Err(_)) | Err(_) => "The instance did not answer".to_owned(),
        }
    }

    async fn client(
        &self,
        mut stream: TcpStream,
        address: IpAddr,
        pending: Place,
    ) -> io::Result<()> {
        // A connection is pending until its login is decided. The place is
        // given back before the answer or the close, so the address can
        // connect again at once.
        let login = match self.next(&mut stream, LOGIN_TIMEOUT).await {
            Ok(Some(login)) => login,
            ended => {
                drop(pending);
                return ended.map(drop);
            }
        };
        // Checked again here: other connections may have failed meanwhile.
        let locked = self.guard.locked(address);
        if login.kind != LOGIN || locked || !same(&login.body, self.password.as_bytes()) {
            tracing::warn!(network.peer.address = %address, "RCON login refused");
            if !locked {
                // Held with the places, so that a guess costs this time also
                // when its client does not wait for the answer.
                tokio::select! {
                    () = clock::sleep(self.guard.failed(address)) => {}
                    () = self.stop.cancelled() => return Ok(()),
                }
            }
            drop(pending);
            return self.answer(&mut stream, -1, COMMAND, "").await;
        }
        self.guard.passed(address);
        drop(pending);
        self.answer(&mut stream, login.id, COMMAND, "").await?;
        while let Some(packet) = self.next(&mut stream, IDLE_TIMEOUT).await? {
            let answer = if packet.kind == COMMAND {
                let line = String::from_utf8_lossy(&packet.body);
                let name = line.split_whitespace().next().unwrap_or_default();
                tracing::info!(minecraft.command.name = name, "RCON command");
                self.run(line.into_owned()).await
            } else {
                format!("Unknown request {:x}", packet.kind)
            };
            self.answer(&mut stream, packet.id, RESPONSE, &answer)
                .await?;
        }
        Ok(())
    }
}
