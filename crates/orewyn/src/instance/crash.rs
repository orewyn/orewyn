//! Crash reports: a panic writes the version, the redacted config, the plugin
//! list and, when recording is on, a redacted copy of the replay
//! ([ADR-0180](../../../docs/adr/ADR-0180-crash-reports.md)). It also ends a
//! process that no longer ticks
//! ([ADR-0330](../../../docs/adr/ADR-0330-end-a-process-that-no-longer-ticks.md)).

use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::{self, BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::oneshot;

use crate::config::Config;
use crate::kernel::KernelStats;

use crate::instance::watchdog::{self, Failure};
use crate::instance::{Instance, redact};

/// Most reports of one process, so that a panic that a client can repeat does
/// not fill the disk.
const MAX_REPORTS: u32 = 5;
/// Largest recording that is copied into a report.
const MAX_REPLAY_BYTES: u64 = 256 << 20;
/// Time for the replay writer to put the queued ticks on disk.
const REPLAY_DRAIN: Duration = Duration::from_millis(200);
/// Time for the caller of [`CrashReporter::guard`] to put its terminal back.
const EXIT_GRACE: Duration = Duration::from_secs(2);
/// Longest the report may take before the process ends without it.
const EXIT_BACKSTOP: Duration = Duration::from_secs(30);

struct Running {
    stats: Arc<KernelStats>,
    loaded: Vec<String>,
    disabled: Vec<(String, String)>,
}

/// What a report is made of.
pub struct CrashReporter {
    dir: PathBuf,
    config: String,
    recording: Option<PathBuf>,
    max_tick_time: Option<Duration>,
    running: Mutex<Option<Running>>,
    written: AtomicU32,
}

impl CrashReporter {
    /// A reporter for an instance with this config. The config file is read
    /// now, so that a report shows what the instance started with.
    #[must_use]
    pub fn new(config: &Config) -> Arc<Self> {
        redact::protect_config(config);
        let text = config
            .source
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map_or_else(|| "# no config file".to_owned(), |t| redact::config(&t));
        Arc::new(Self {
            dir: config.crash_report_dir.clone(),
            config: text,
            recording: config.replay.record.then(|| config.replay.path.clone()),
            max_tick_time: config.max_tick_time,
            running: Mutex::new(None),
            written: AtomicU32::new(0),
        })
    }

    /// Adds the plugin list of a started instance to later reports.
    pub fn watch(&self, instance: &Instance) {
        let report = instance.load_report();
        *self.running.lock().unwrap_or_else(PoisonError::into_inner) = Some(Running {
            stats: instance.kernel_stats(),
            loaded: report.loaded.clone(),
            disabled: report.disabled.clone(),
        });
    }

    /// Ends the process with status 1 once the instance cannot tick again: one
    /// tick ran past `max-tick-time-ms`, which is reported here, or the kernel
    /// thread panicked, which the panic hook reported. The receiver hears it
    /// first, so that the caller can put its terminal back.
    ///
    /// # Errors
    ///
    /// The watching thread cannot start.
    pub fn guard(self: &Arc<Self>, instance: &Instance) -> io::Result<oneshot::Receiver<()>> {
        let (tell, told) = oneshot::channel();
        let (reporter, stats) = (Arc::clone(self), instance.kernel_stats());
        let limit = self.max_tick_time;
        crate::kernel::spawn_thread("orewyn-watchdog", move || {
            let Some(failure) = watchdog::wait(&stats, limit) else {
                return;
            };
            // Armed before any output: a log that nobody reads blocks its writer.
            let _backstop = crate::kernel::spawn_thread("orewyn-watchdog-exit", || {
                std::thread::sleep(EXIT_BACKSTOP);
                std::process::exit(1);
            });
            reporter.failed(failure);
            let _ = tell.send(());
            std::thread::sleep(EXIT_GRACE);
            std::process::exit(1);
        })?;
        Ok(told)
    }

    #[allow(clippy::print_stderr, reason = "the log may be what hangs")]
    fn failed(&self, failure: Failure) {
        let Failure::Hung(ran) = failure else {
            tracing::error!("the kernel thread panicked: ending the process");
            return;
        };
        let what = format!(
            "a tick has run for {} ms, over max-tick-time-ms: ending the process. What the tick holds is not saved",
            ran.as_millis()
        );
        eprintln!("{what}");
        match self.write(&what, false) {
            Ok(Some(path)) => eprintln!("crash report: {}", path.display()),
            Ok(None) => {}
            Err(e) => eprintln!("the crash report could not be written: {e}"),
        }
    }

    /// Makes every panic of the process print its redacted message and write a
    /// report. Replaces the panic hook, so that the unredacted default message
    /// is not printed.
    #[allow(clippy::print_stderr, reason = "the log may be what panicked")]
    pub fn install(self: &Arc<Self>) {
        let reporter = Arc::clone(self);
        std::panic::set_hook(Box::new(move |info| {
            let thread = std::thread::current();
            let what = redact::text(&format!(
                "thread '{}' panicked: {info}",
                thread.name().unwrap_or("?")
            ));
            eprintln!("{what}");
            match reporter.write(&what, true) {
                Ok(Some(path)) => eprintln!("crash report: {}", path.display()),
                Ok(None) => {}
                Err(e) => eprintln!("the crash report could not be written: {e}"),
            }
        }));
    }

    /// Writes one report about `what`. `None` once [`MAX_REPORTS`] exist.
    ///
    /// # Errors
    ///
    /// The directory or the report cannot be written.
    fn write(&self, what: &str, trace: bool) -> io::Result<Option<PathBuf>> {
        let n = self.written.fetch_add(1, Ordering::Relaxed);
        if n >= MAX_REPORTS {
            return Ok(None);
        }
        std::fs::create_dir_all(&self.dir)?;
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let stem = format!("crash-{unix_ms}-{}-{n}", std::process::id());
        let replay = self.copy_replay(&stem);
        // The stack of the watchdog says nothing about the tick.
        let trace = if trace {
            let stack = std::backtrace::Backtrace::force_capture().to_string();
            format!("backtrace:\n{}\n", redact::text(&stack))
        } else {
            String::new()
        };
        let mut out = format!(
            "orewyn crash report\nversion: {} (Minecraft {}, protocol {})\ntime: {unix_ms} ms since 1970\n\n{what}\n\n{trace}",
            env!("CARGO_PKG_VERSION"),
            crate::version::VERSION_NAME,
            crate::version::PROTOCOL_VERSION,
        );
        self.plugins(&mut out);
        let _ = write!(
            out,
            "\nreplay: {replay}\n\nconfig (redacted):\n{}",
            self.config
        );
        let path = self.dir.join(format!("{stem}.txt"));
        private_file(&path)?.write_all(out.as_bytes())?;
        Ok(Some(path))
    }

    fn plugins(&self, out: &mut String) {
        // `try_lock`: the panic may come from the thread that holds the lock.
        let running = self.running.try_lock().ok();
        let Some(r) = running.as_ref().and_then(|r| r.as_ref()) else {
            out.push_str("plugins: the instance had not started\n");
            return;
        };
        let mut running_now = r.stats.plugins();
        if running_now.is_empty() {
            running_now.clone_from(&r.loaded);
        }
        let _ = writeln!(out, "plugins: {}", running_now.join(", "));
        for (plugin, why) in r.disabled.iter().chain(&r.stats.disabled_plugins()) {
            let _ = writeln!(out, "disabled: {plugin}: {}", redact::text(why));
        }
        for (plugin, why) in r.stats.critical_plugins() {
            let _ = writeln!(out, "critical: {plugin}: {}", redact::text(&why));
        }
        for (plugin, why) in r.stats.failing_plugins() {
            let _ = writeln!(out, "failing: {plugin}: {}", redact::text(&why));
        }
        let _ = writeln!(out, "tick: {}", r.stats.ticks());
    }

    /// Copies the recording with addresses and secrets removed. Says where it
    /// is, or why there is none.
    fn copy_replay(&self, stem: &str) -> String {
        let Some(source) = &self.recording else {
            return "recording is off (`replay.record` or `--record` turns it on)".to_owned();
        };
        std::thread::sleep(REPLAY_DRAIN);
        let name = format!("{stem}.orewynrpl");
        match copy(source, &self.dir.join(&name)) {
            Ok(ticks) => format!("{name}, {ticks} ticks, addresses removed"),
            Err(e) => format!("not copied from {}: {e}", source.display()),
        }
    }
}

fn copy(from: &Path, to: &Path) -> anyhow::Result<usize> {
    let size = std::fs::metadata(from)?.len();
    anyhow::ensure!(
        size <= MAX_REPLAY_BYTES,
        "the recording has {size} bytes, over the limit of {MAX_REPLAY_BYTES}"
    );
    let bytes = std::fs::read(from)?;
    let mut out = BufWriter::new(private_file(to)?);
    let ticks = crate::kernel::replay::rewrite(&bytes, &mut out, redact::replay)?;
    out.flush()?;
    Ok(ticks)
}

/// A new file that only the instance's user can read.
pub(crate) fn private_file(path: &Path) -> io::Result<std::fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
