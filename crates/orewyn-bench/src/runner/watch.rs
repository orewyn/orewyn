//! Watching a child process: CPU time and resident memory, sampled.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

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

/// A sampler of one process. Dropping it stops the sampling.
pub struct Watch {
    pid: u32,
    samples: Arc<Mutex<Vec<Sample>>>,
    sampler: tokio::task::JoinHandle<()>,
}

impl Watch {
    /// Samples the process `pid` until dropped.
    #[must_use]
    pub fn new(pid: u32) -> Self {
        let samples = Arc::new(Mutex::new(Vec::new()));
        let task = tokio::spawn(sample(pid, Arc::clone(&samples)));
        Self {
            pid,
            samples,
            sampler: task,
        }
    }

    /// The samples so far.
    #[must_use]
    pub fn samples(&self) -> Vec<Sample> {
        self.samples.lock().map(|v| v.clone()).unwrap_or_default()
    }

    /// CPU time used up to the latest sample, in milliseconds.
    #[must_use]
    pub fn cpu_ms(&self) -> u64 {
        self.samples
            .lock()
            .ok()
            .and_then(|v| v.last().map(|s| s.cpu_ms))
            .unwrap_or(0)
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
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.sampler.abort();
    }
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

/// Sends SIGTERM. `ponytail:` the `kill` command, because orewyn code has no
/// `unsafe` for `libc::kill`; upgrade to a signal crate when Windows runs
/// the gate.
pub fn terminate(pid: u32) {
    let _ = std::process::Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();
}
