//! One running side: start, wait until it answers, talk to its console, stop.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::tools::testclient::TestClient;

use super::setup::Setup;
use crate::tools::bench::error::BenchError;
use crate::tools::bench::runner::watch::{Watch, terminate};

/// How long a side may take to answer its first status request.
const READY: Duration = Duration::from_mins(5);
/// How long it may take to stop and save.
const STOP: Duration = Duration::from_mins(5);

/// A running side.
pub struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    /// CPU and memory.
    pub watch: Watch,
    /// Where players connect.
    pub addr: SocketAddr,
    /// Seconds from the start of the process to its first status answer.
    pub start_s: f64,
    log: Arc<Mutex<Vec<String>>>,
}

fn collect(
    from: impl std::io::Read + Send + 'static,
    mut file: std::fs::File,
    into: Arc<Mutex<Vec<String>>>,
) {
    std::thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            let _ = writeln!(file, "{line}");
            if let Ok(mut log) = into.lock() {
                log.push(line);
            }
        }
    });
}

async fn answers(addr: SocketAddr) -> bool {
    let Ok(mut client) = TestClient::connect(addr).await else {
        return false;
    };
    client.status_and_ping().await.is_ok()
}

impl Drop for Server {
    /// A comparison that fails must not leave a server running.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    /// Starts `setup` and waits for its first status answer.
    ///
    /// # Errors
    ///
    /// Fails if the process cannot start, exits or does not answer in time.
    pub async fn start(setup: &mut Setup, log_file: &Path) -> Result<Self, BenchError> {
        let file = std::fs::File::create(log_file)?;
        let began = Instant::now();
        let mut child = setup
            .command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(file.try_clone()?))
            .spawn()?;
        let log = Arc::new(Mutex::new(Vec::new()));
        if let Some(out) = child.stdout.take() {
            collect(out, file, Arc::clone(&log));
        }
        let watch = Watch::new(child.id());
        let addr = SocketAddr::from(([127, 0, 0, 1], setup.port));
        while !answers(addr).await {
            if child.try_wait()?.is_some() || began.elapsed() > READY {
                let _ = child.kill();
                return Err(BenchError::Instance(format!(
                    "no answer from the server ({}); see {}",
                    setup
                        .command
                        .get_args()
                        .collect::<Vec<_>>()
                        .join(std::ffi::OsStr::new(" "))
                        .display(),
                    log_file.display()
                )));
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let start_s = began.elapsed().as_secs_f64();
        let stdin = child.stdin.take();
        Ok(Self {
            child,
            stdin,
            watch,
            addr,
            start_s,
            log,
        })
    }

    /// Writes a console command.
    ///
    /// # Errors
    ///
    /// Fails if the console is closed.
    pub fn command(&mut self, line: &str) -> Result<(), BenchError> {
        if let Some(stdin) = self.stdin.as_mut() {
            writeln!(stdin, "{line}")?;
            stdin.flush()?;
        }
        Ok(())
    }

    /// The last console line that contains `needle`.
    #[must_use]
    pub fn last_line(&self, needle: &str) -> Option<String> {
        let log = self.log.lock().ok()?;
        log.iter().rev().find(|l| l.contains(needle)).cloned()
    }

    /// Asks the side to stop (`console` for vanilla, else SIGTERM) and waits.
    ///
    /// # Errors
    ///
    /// Fails if it does not exit in time.
    pub async fn stop(mut self, console: bool) -> Result<(), BenchError> {
        if console {
            self.command("stop")?;
        } else {
            terminate(self.child.id());
        }
        let began = Instant::now();
        while self.child.try_wait()?.is_none() {
            if began.elapsed() > STOP {
                let _ = self.child.kill();
                return Err(BenchError::Instance(format!("no stop within {STOP:?}")));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Ok(())
    }
}
