//! Tells systemd how the instance is, over the socket of `sd_notify(3)`, when
//! a unit of `Type=notify` runs it
//! ([ADR-3750](../../../../../docs/adr/ADR-3750-systemd-reads-the-state-of-the-health-checks.md)).
//! It says what the health checks say, so the two never disagree.

use std::ffi::{OsStr, OsString};
use std::io;
#[cfg(target_os = "linux")]
use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::net::{SocketAddr, UnixDatagram};
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use super::probe::State;
use crate::clock::{self, Clock};

/// How often a stop that has begun is looked for.
const STEP: Duration = Duration::from_millis(100);
/// How often readiness is asked.
const ASK: Duration = Duration::from_secs(1);
/// What one request for more time gives.
const EXTEND: &str = "EXTEND_TIMEOUT_USEC=30000000";
/// How often more time is asked for, well within what one request gives.
const EXTEND_EVERY: Duration = Duration::from_secs(10);
/// Longest a stop asks for more time, so that systemd still ends one that hangs.
// ponytail: a fixed limit; ask only while the save makes progress once the kernel tells it.
const LONGEST_STOP: Duration = Duration::from_mins(30);

/// The socket that systemd named.
pub(super) struct Systemd {
    socket: UnixDatagram,
    to: SocketAddr,
    /// How often `WATCHDOG=1` is due.
    watchdog: Option<Duration>,
}

impl Systemd {
    /// `None` without `NOTIFY_SOCKET`.
    pub(super) fn from_env() -> Option<Self> {
        let name = std::env::var_os("NOTIFY_SOCKET").filter(|name| !name.is_empty())?;
        let watchdog = watchdog(
            std::env::var_os("WATCHDOG_USEC"),
            std::env::var_os("WATCHDOG_PID"),
        );
        match Self::new(&name, watchdog) {
            Ok(systemd) => Some(systemd),
            Err(e) => {
                tracing::warn!(exception.message = %e, "NOTIFY_SOCKET cannot be used");
                None
            }
        }
    }

    fn new(name: &OsStr, watchdog: Option<Duration>) -> io::Result<Self> {
        let socket = UnixDatagram::unbound()?;
        // A full buffer loses a message instead of holding the caller.
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            to: address(name)?,
            watchdog,
        })
    }

    fn send(&self, message: &str) {
        if let Err(e) = self.socket.send_to_addr(message.as_bytes(), &self.to) {
            tracing::debug!(exception.message = %e, "systemd did not get a message");
        }
    }

    /// A stop begins. Sent by the caller, so that a short stop says it too.
    pub(super) fn stopping(&self) {
        self.send(&format!("STOPPING=1\nSTATUS=stopping\n{EXTEND}"));
    }

    /// Reports `state` until `stop`.
    pub(super) async fn report(&self, state: &State, stop: &CancellationToken, clock: &dyn Clock) {
        let both = async { tokio::join!(self.beat(state), self.follow(state, clock)) };
        stop.run_until_cancelled(both).await;
    }

    /// Sends `WATCHDOG=1` while the instance is alive.
    async fn beat(&self, state: &State) {
        let Some(every) = self.watchdog else {
            return;
        };
        // systemd's watchdog ends when a stop begins.
        while !state.is_stopping() {
            if state.dead().is_none() {
                self.send("WATCHDOG=1");
            }
            clock::sleep(every).await;
        }
    }

    /// `READY=1` and the status, then more time for as long as a stop takes.
    async fn follow(&self, state: &State, clock: &dyn Clock) {
        self.until_stopping(state, clock).await;
        let began = clock.now();
        while clock.since(began) < LONGEST_STOP {
            self.send(EXTEND);
            clock::sleep(EXTEND_EVERY).await;
        }
    }

    async fn until_stopping(&self, state: &State, clock: &dyn Clock) {
        let (mut ready, mut said) = (false, None);
        let mut asked = None;
        while !state.is_stopping() {
            if asked.is_none_or(|at| clock.since(at) >= ASK) {
                asked = Some(clock.now());
                let why = state.unready().await;
                // Not after `STOPPING=1`, which may have been sent meanwhile.
                if state.is_stopping() {
                    return;
                }
                if said != Some(why) {
                    said = Some(why);
                    let status = why.unwrap_or("ready");
                    let first = if why.is_none() && !ready {
                        "READY=1\n"
                    } else {
                        ""
                    };
                    ready |= why.is_none();
                    self.send(&format!("{first}STATUS={status}"));
                }
                // A start that has ended and waits for another instance, or for
                // its storage, is not a start that hangs.
                if !ready && state.has_started() && state.dead().is_none() {
                    self.send(EXTEND);
                }
            }
            clock::sleep(STEP).await;
        }
    }
}

/// A path, or on Linux a name in the abstract namespace, written `@name`.
fn address(name: &OsStr) -> io::Result<SocketAddr> {
    match name.as_bytes() {
        [b'/', ..] => SocketAddr::from_pathname(name),
        #[cfg(target_os = "linux")]
        [b'@', abstracted @ ..] => SocketAddr::from_abstract_name(abstracted),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "neither a path nor an abstract name",
        )),
    }
}

/// Half of `WATCHDOG_USEC`, as `sd_watchdog_enabled(3)` asks, if it is meant
/// for this process.
fn watchdog(usec: Option<OsString>, pid: Option<OsString>) -> Option<Duration> {
    if pid.is_some_and(|pid| pid.to_str() != Some(&std::process::id().to_string())) {
        return None;
    }
    let usec: u64 = usec?.to_str()?.parse().ok()?;
    (usec > 1).then(|| Duration::from_micros(usec / 2))
}

#[cfg(test)]
mod tests;
