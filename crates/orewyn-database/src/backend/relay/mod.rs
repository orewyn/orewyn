//! What bounds the bytes that a database server sends (CWE-789). The `MySQL`
//! and `PostgreSQL` drivers reserve memory for a whole row before the host sees
//! its size, and have no limit of their own. So they connect to a socket of the
//! host, which checks what the server sends before the driver gets it.

mod connect;
mod mysql;
mod pass;
mod postgres;

pub(super) use mysql::mysql;
pub(super) use postgres::postgres;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use orewyn_model::clock::{Clock, sleep};
use tempfile::TempDir;
use tokio::net::UnixListener;
use tokio::task::AbortHandle;

use crate::error::Error;
use connect::{RETRY, Server};
use pass::pass;

/// How long the reason of a closed connection explains an error.
const FRESH: Duration = Duration::from_secs(1);

/// Why the relay closed a connection last. The driver sees only the end of it.
type Reason = Mutex<Option<(Instant, Error)>>;

/// The socket that the connections of one pool go through.
pub(crate) struct Relay {
    /// Only the user of the instance may enter it, so nobody else on the
    /// machine reaches the database through the host.
    directory: TempDir,
    reason: Arc<Reason>,
    accept: AbortHandle,
    clock: Arc<dyn Clock>,
}

impl Relay {
    /// Listens on the socket `file` in a directory of its own. `timeout` is
    /// how long a connection waits for a server that is not up yet.
    fn open(
        server: Server,
        file: &str,
        timeout: Duration,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, Error> {
        use std::os::unix::fs::PermissionsExt as _;

        let directory = tempfile::Builder::new()
            .prefix("orewyn-db-")
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .map_err(io_error)?;
        let listener = UnixListener::bind(directory.path().join(file)).map_err(io_error)?;
        let reason = Arc::new(Reason::default());
        let accept = tokio::spawn(accept(
            listener,
            server,
            timeout,
            Arc::clone(&reason),
            Arc::clone(&clock),
        ));
        Ok(Self {
            directory,
            reason,
            accept: accept.abort_handle(),
            clock,
        })
    }

    fn directory(&self) -> &Path {
        self.directory.path()
    }

    fn socket(&self, file: &str) -> PathBuf {
        self.directory().join(file)
    }

    /// Replaces the end of a connection by the reason that the relay had.
    // ponytail: one reason for the pool; with several connections closed at once
    // an error can get the reason of another one. Give each connection a socket
    // of its own when that misleads somebody.
    pub(super) fn explain(&self, error: Error) -> Error {
        if !matches!(error, Error::Sql(sqlx::Error::Io(_))) {
            return error;
        }
        let mut reason = self.reason.lock().unwrap_or_else(PoisonError::into_inner);
        match reason.take() {
            Some((at, why)) if self.clock.since(at) < FRESH => why,
            _ => error,
        }
    }
}

impl Drop for Relay {
    /// Connections that are open end on their own, when the driver closes them.
    fn drop(&mut self) {
        self.accept.abort();
    }
}

fn io_error(error: io::Error) -> Error {
    Error::Sql(sqlx::Error::Io(error))
}

async fn accept(
    listener: UnixListener,
    server: Server,
    timeout: Duration,
    reason: Arc<Reason>,
    clock: Arc<dyn Clock>,
) -> ! {
    let server = Arc::new(server);
    loop {
        // The host can be out of files for a moment.
        let Ok((mut driver, _)) = listener.accept().await else {
            sleep(RETRY).await;
            continue;
        };
        let (server, reason) = (Arc::clone(&server), Arc::clone(&reason));
        let clock = Arc::clone(&clock);
        tokio::spawn(async move {
            let done = match server.connect(timeout, &*clock).await {
                Ok(stream) => pass(&mut driver, stream, server.limit()).await,
                Err(why) => Err(why),
            };
            // The driver sees the end only after the reason is there.
            if let Err(why) = done {
                let mut reason = reason.lock().unwrap_or_else(PoisonError::into_inner);
                *reason = Some((clock.now(), why));
            }
            drop(driver);
        });
    }
}
