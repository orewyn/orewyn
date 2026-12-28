//! Running a scenario at one size against the real binary.

mod build;
mod console;
mod lines;
mod process;
mod result;
mod stage;
mod template;
pub mod watch;

use std::path::PathBuf;
use std::time::{Duration, Instant};

pub use build::{Build, server_binary};
pub use lines::{Line, read_lines};
pub use result::{Parts, RunResult, Window, summarize, unix_ms};
pub(crate) use stage::free_port;

use crate::tools::bench::error::BenchError;
use crate::tools::bench::library::Library;
use crate::tools::bench::scenario::Scenario;
use crate::tools::bench::swarm::{LEAD, Swarm, TICK};

/// Runs scenarios against the instance binary.
#[derive(Debug, Clone)]
pub struct Runner {
    root: PathBuf,
    binary: PathBuf,
    work: PathBuf,
    verify_codecs: bool,
    env: Vec<(String, String)>,
}

impl Runner {
    /// A runner for the repository at `root`; builds the instance binary.
    ///
    /// # Errors
    ///
    /// Fails if the build fails.
    pub fn new(root: PathBuf, build: Build, verify_codecs: bool) -> Result<Self, BenchError> {
        let binary = server_binary(&root, build)?;
        Ok(Self::with_binary(root, binary, verify_codecs))
    }

    /// A runner that uses the instance binary at `binary`.
    #[must_use]
    pub fn with_binary(root: PathBuf, binary: PathBuf, verify_codecs: bool) -> Self {
        let work = root.join("target/orewyn-bench/runs");
        Self {
            root,
            binary,
            work,
            verify_codecs,
            env: Vec::new(),
        }
    }

    /// Sets an environment variable of every instance this runner starts.
    #[must_use]
    pub fn env(mut self, key: &str, value: &str) -> Self {
        self.env.push((key.to_owned(), value.to_owned()));
        self
    }

    /// Runs `scenario` at `size` once.
    ///
    /// # Errors
    ///
    /// Fails if the instance cannot start or stop cleanly, or the swarm
    /// cannot run at this size.
    pub async fn run(
        &self,
        lib: &Library,
        scenario: &Scenario,
        size: u64,
    ) -> Result<RunResult, BenchError> {
        let dir = self
            .work
            .join(format!("{}-{}", std::process::id(), unique()));
        let staged = stage::stage(&self.root, scenario, size, &dir)?;
        let metrics = dir.join("metrics.jsonl");
        let instance = process::start(
            &self.binary,
            &self.env,
            &staged.config,
            staged.port,
            &metrics,
            &dir.join("instance.log"),
        )
        .await?;
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], staged.port));
        let began = Instant::now();
        let began_ms = unix_ms();
        let rcon = staged.rcon.as_ref().map(|(p, word)| (*p, word.as_str()));
        let swarm = Swarm::new().verify_codecs(self.verify_codecs);
        let (observed, ()) = tokio::try_join!(
            swarm.run_with(addr, scenario, &lib.behaviours, size),
            console::type_commands(rcon, scenario, size, began + LEAD),
        )?;
        let warm = LEAD + TICK * scenario.warmup_ticks;
        let window = Window {
            from: began + warm,
            to: began + LEAD + TICK * scenario.total_ticks(),
            from_ms: began_ms + millis(warm),
            to_ms: began_ms + millis(LEAD + TICK * scenario.total_ticks()),
            ticks: scenario.ticks,
        };
        let (samples, peak) = (instance.samples(), instance.peak_rss());
        instance.stop().await?;
        let lines = read_lines(&std::fs::read_to_string(&metrics).unwrap_or_default());
        let result = summarize(&Parts {
            scenario: &scenario.id,
            size,
            observed: &observed,
            lines: &lines,
            samples: &samples,
            peak_rss: peak,
            window,
            log: &std::fs::read_to_string(dir.join("instance.log")).unwrap_or_default(),
        });
        let _ = std::fs::remove_dir_all(&dir);
        Ok(result)
    }
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

fn unique() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}
