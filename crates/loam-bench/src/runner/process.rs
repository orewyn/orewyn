//! The instance as a child process: start, sample, stop.

use std::net::SocketAddr;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tokio::process::{Child, Command};

use crate::error::BenchError;

/// How long the instance gets to start listening.
const READY: Duration = Duration::from_mins(1);
/// How long it gets to stop.
const STOP: Duration = Duration::from_secs(20);
/// How often the sampler reads the process.
const SAMPLE: Duration = Duration::from_millis(100);

/// One reading of the child process.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    /// When.
    pub at: Instant,
    /// CPU time used so far, in milliseconds.
    pub cpu_ms: u64,
    /// Resident memory now, in bytes.
    pub rss: u64,
}

/// A running instance.
pub struct RunningInstance {
    child: Child,
    pid: u32,
    samples: Arc<Mutex<Vec<Sample>>>,
    sampler: tokio::task::JoinHandle<()>,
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
    let samples = Arc::new(Mutex::new(Vec::new()));
    let watcher = tokio::spawn(sample(pid, Arc::clone(&samples)));
    Ok(RunningInstance {
        child,
        pid,
        samples,
        sampler: watcher,
    })
}

#[allow(
    clippy::infinite_loop,
    reason = "the sampler runs until its task is aborted, and an async fn cannot return `!`"
)]
async fn sample(pid: u32, out: Arc<Mutex<Vec<Sample>>>) {
    let Ok(mut system) = System::new() else {
        return;
    };
    let pid = Pid::from_u32(pid);
    let kind = ProcessRefreshKind::nothing().with_cpu().with_memory();
    loop {
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, kind);
        if let (Some(p), Ok(mut v)) = (system.process(pid), out.lock()) {
            v.push(Sample {
                at: Instant::now(),
                cpu_ms: p.accumulated_cpu_time(),
                rss: p.memory(),
            });
        }
        tokio::time::sleep(SAMPLE).await;
    }
}

impl RunningInstance {
    /// The samples so far.
    #[must_use]
    pub fn samples(&self) -> Vec<Sample> {
        self.samples.lock().map(|v| v.clone()).unwrap_or_default()
    }

    /// The peak resident memory in bytes: the kernel's high-water mark where
    /// the platform has one (`VmHWM` on Linux), else the largest sample.
    #[must_use]
    pub fn peak_rss(&self) -> u64 {
        let sampled = self.samples().iter().map(|s| s.rss).max().unwrap_or(0);
        std::fs::read_to_string(format!("/proc/{}/status", self.pid))
            .ok()
            .and_then(|s| {
                s.lines()
                    .find_map(|l| l.strip_prefix("VmHWM:"))
                    .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
            })
            .map_or(sampled, |kib| kib * 1024)
    }

    /// Stops the instance gracefully and checks that it exits with status 0.
    ///
    /// # Errors
    ///
    /// Fails if it does not exit in time or exits with an error.
    pub async fn stop(mut self) -> Result<(), BenchError> {
        self.sampler.abort();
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

/// Sends SIGTERM. `ponytail:` the `kill` command, because Loam code has no
/// `unsafe` for `libc::kill`; upgrade to a signal crate when Windows runs
/// the gate.
fn terminate(pid: u32) {
    let _ = std::process::Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();
}
