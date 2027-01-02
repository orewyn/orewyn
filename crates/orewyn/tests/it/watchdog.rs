//! A hung tick and a panic of the kernel thread both end the process, with a
//! crash report and a status that is not 0.

use crate::common::clock;
use crate::common::clock::count_ticks;
use crate::common::movement::PATIENCE;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::config::LogSettings;
use orewyn::instance::otlp::Export;
use orewyn::instance::{CrashReporter, Instance, logging};
use orewyn::kernel::{PluginFault, PluginInstance, TickInput, TickOutput, TrapSignal};
use orewyn::plugin::host::{NativeContext, NativePlugin};
use orewyn::tools::testclient::TestClient;

use crate::crash::{ALONE, WAITED_FOR, reports, run_alone, write_config};

/// A plugin that hears status pings.
pub(crate) const STATUS_MANIFEST: &str = "id = \"test:bomb\"\nversion = \"1.0.0\"\n\
         [provides]\n\"test:engine-collision/api\" = \"1.0.0\"\n\
         [events.\"orewyn:status/ping\"]\n";

#[derive(Clone, Copy)]
enum Fail {
    Hang,
    Panic,
}

/// A native plugin that fails on the first status ping it sees.
struct Broken(Fail);

impl NativePlugin for Broken {
    fn manifest(&self) -> &'static str {
        STATUS_MANIFEST
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(self)
    }
}

impl PluginInstance for Broken {
    #[allow(clippy::panic_in_result_fn, reason = "the panic is what is tested")]
    fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        if input.decide.is_empty() {
            return Ok(TickOutput::default());
        }
        match self.0 {
            // Longer than the test waits for the process to end.
            Fail::Hang => clock::blocking::sleep(Duration::from_secs(3600)),
            Fail::Panic => panic!("planted panic"),
        }
        Ok(TickOutput::default())
    }

    /// The tick waits for the call however long it takes: a hang has to hold the tick, and a
    /// late call would never run, so the one ping of the test would be lost.
    fn deadline(&self) -> Option<Duration> {
        Some(WAITED_FOR)
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn report_traps(&mut self, _: &TrapSignal) {}
}

/// How long [`SlowTerminal`] takes one line: over the second that the watchdog waits for the
/// tick and the two that it then gives its caller, so that only a flush gets the next line out.
const SLOW_LINE: Duration = Duration::from_secs(4);

/// A terminal that stalls on the line that says so.
struct SlowTerminal;

impl std::io::Write for SlowTerminal {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        if line.windows(6).any(|part| part == b"stalls") {
            clock::blocking::sleep(SLOW_LINE);
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Starts the log of the process with files in `dir`.
fn start_slow_log(dir: &Path) -> logging::FlushOnDrop {
    let settings = LogSettings {
        dir: Some(dir.join("logs")),
        // One file that holds every line.
        max_size: 64 << 20,
        max_files: 1,
        ..LogSettings::default()
    };
    let (plugins, export) = (BTreeMap::new(), Export::default());
    logging::init(&settings, &plugins, &export, || SlowTerminal).unwrap()
}

/// Leaves a line queued behind one that stalls, which the files must still get.
fn queue_lines() {
    tracing::info!("the terminal stalls here");
    tracing::info!("the last line before the end");
}

/// Runs an instance as the binary does, until the watchdog ends the process.
async fn run_until_ended(dir: &Path, fail: Fail) {
    let file = write_config(dir, &dir.join("crash-reports"));
    let text = std::fs::read_to_string(&file).unwrap();
    // A stored world, so that there is something to save.
    let world = format!(
        "[worlds.\"orewyn:world\"]\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        dir.join("world").display().to_string()
    );
    let text = text.replace("[worlds.\"orewyn:world\"]\n", &world);
    std::fs::write(&file, format!("max-tick-time-ms = 1000\n{text}")).unwrap();
    let config = Config::load(&file).unwrap();
    let crashes = CrashReporter::new(&config);
    crashes.install();
    // The process ends from outside, so nothing drops this and flushes for it.
    let _log = start_slow_log(dir);
    let instance = Instance::start_with(&config, vec![Box::new(Broken(fail))])
        .await
        .inspect(count_ticks)
        .unwrap();
    crashes.watch(&instance);
    // Nobody listens, as a caller that is stuck: the process still ends.
    let _dead = crashes.guard(&instance).unwrap();
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    player.login("Dee", |_, _| {}).await.unwrap();
    player.configure(None).await.unwrap();
    player.join().await.unwrap();
    queue_lines();
    let mut ping = TestClient::connect(instance.local_addr()).await.unwrap();
    let _ = ping.status().await;
    // The watchdog ends the process from outside. The long limit only ends a hang.
    tokio::time::timeout(PATIENCE, std::future::pending::<()>())
        .await
        .expect("the watchdog did not end the process");
}

struct Ended {
    report: String,
    /// The players that the world's folder holds.
    saved_players: usize,
}

/// What the process of `name` left, after it ended with status 1.
async fn ended_with_a_report(name: &str, fail: Fail) -> Option<Ended> {
    if let Some(dir) = std::env::var_os(ALONE) {
        run_until_ended(Path::new(&dir), fail).await;
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let status = run_alone(name, dir.path().as_os_str());
    assert_eq!(status.code(), Some(1), "{status}");
    let out = dir.path().join("crash-reports");
    let report = reports(&out)
        .into_iter()
        .find(|n| Path::new(n).extension().is_some_and(|e| e == "txt"))
        .expect("a report");
    let players = std::fs::read_dir(dir.path().join("world/players/data"));
    let log = std::fs::read_to_string(dir.path().join("logs/latest.log")).unwrap();
    assert!(log.contains("the last line before the end"), "{log}");
    Some(Ended {
        report: std::fs::read_to_string(out.join(report)).unwrap(),
        saved_players: players.map_or(0, Iterator::count),
    })
}

#[tokio::test]
async fn a_hung_tick_ends_the_process() {
    let name = "watchdog::a_hung_tick_ends_the_process";
    let Some(end) = ended_with_a_report(name, Fail::Hang).await else {
        return;
    };
    let report = end.report;
    assert!(report.contains("over max-tick-time-ms"), "{report}");
    assert!(report.contains("test:bomb"), "{report}");
    assert_eq!(end.saved_players, 0, "nothing is saved from a stuck thread");
}

#[tokio::test]
async fn a_panic_of_the_kernel_thread_ends_the_process() {
    let name = "watchdog::a_panic_of_the_kernel_thread_ends_the_process";
    let Some(end) = ended_with_a_report(name, Fail::Panic).await else {
        return;
    };
    assert!(
        end.report.contains("planted panic"),
        "{report}",
        report = end.report
    );
    assert_eq!(end.saved_players, 1, "the thread saves after its panic");
}
