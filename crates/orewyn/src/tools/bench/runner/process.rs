//! The instance as a child process: start, sample, stop.

use std::net::SocketAddr;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::process::{Child, Command};

use super::watch::{Sample, Watch, terminate};
use crate::tools::bench::error::BenchError;

/// How long the instance gets to start listening.
const READY: Duration = Duration::from_mins(1);
/// How long it gets to stop.
const STOP: Duration = Duration::from_secs(20);
/// A running instance.
pub struct RunningInstance {
    child: Child,
    pid: u32,
    watch: Watch,
}

/// Starts `binary` with `config`, writing metrics to `metrics`, and waits
/// until it accepts connections.
///
/// # Errors
///
/// Fails if the process cannot start, exits early or does not listen in time.
pub async fn start(
    binary: &Path,
    env: &[(String, String)],
    config: &Path,
    port: u16,
    metrics: &Path,
    log: &Path,
) -> Result<RunningInstance, BenchError> {
    let log_file = std::fs::File::create(log)?;
    let mut child = Command::new(binary)
        .arg("--config")
        .arg(config)
        .arg("--metrics-out")
        .arg(metrics)
        .env("RUST_LOG", "warn")
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file.try_clone()?))
        .stderr(Stdio::from(log_file))
        .spawn()
        .map_err(|e| BenchError::Instance(format!("{}: {e}", binary.display())))?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let started = Instant::now();
    loop {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            break;
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(BenchError::Instance(format!(
                "the instance exited with {status} before it listened; see {}",
                log.display()
            )));
        }
        if started.elapsed() > READY {
            let _ = child.kill().await;
            return Err(BenchError::Instance(format!(
                "the instance did not listen within {READY:?}"
            )));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let pid = child.id().unwrap_or(0);
    Ok(RunningInstance {
        child,
        pid,
        watch: Watch::new(pid),
    })
}

impl RunningInstance {
    /// The samples so far.
    #[must_use]
    pub fn samples(&self) -> Vec<Sample> {
        self.watch.samples()
    }

    /// The peak resident memory in bytes ([`Watch::peak_rss`]).
    #[must_use]
    pub fn peak_rss(&self) -> u64 {
        self.watch.peak_rss()
    }

    /// Stops the instance gracefully and checks that it exits with status 0.
    ///
    /// # Errors
    ///
    /// Fails if it does not exit in time or exits with an error.
    pub async fn stop(mut self) -> Result<(), BenchError> {
        terminate(self.pid);
        match tokio::time::timeout(STOP, self.child.wait()).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(BenchError::Instance(format!(
                "the instance exited with {status}"
            ))),
            Ok(Err(e)) => Err(BenchError::Instance(e.to_string())),
            Err(_) => {
                let _ = self.child.kill().await;
                Err(BenchError::Instance(format!(
                    "the instance did not stop within {STOP:?}"
                )))
            }
        }
    }
}
