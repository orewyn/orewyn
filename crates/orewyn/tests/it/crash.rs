//! A forced panic writes a crash report with no secret and no player address.

use crate::common::clock;
use crate::common::clock::count_ticks;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{CrashReporter, Instance};
use orewyn::kernel::replay::{ReplayFile, read};
use orewyn::kernel::{PluginFault, PluginInstance, TickInput, TickOutput, TrapSignal};
use orewyn::model::Input;
use orewyn::plugin::host::{NativeContext, NativePlugin};
use orewyn::tools::testclient::TestClient;
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpStream;

/// A deadline that no call of a test plugin reaches.
pub(crate) const WAITED_FOR: Duration = Duration::from_secs(3600);

/// A native plugin that panics on the first status ping it sees.
struct Bomb;

impl NativePlugin for Bomb {
    fn manifest(&self) -> &'static str {
        "id = \"test:bomb\"\nversion = \"1.0.0\"\n\
         [provides]\n\"test:engine-collision/api\" = \"1.0.0\"\n\
         [events.\"orewyn:status/ping\"]\n\
         [permissions]\nrequest = [\"host:http/serve\"]\n"
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(self)
    }
}

impl PluginInstance for Bomb {
    #[allow(clippy::panic_in_result_fn, reason = "the panic is what is tested")]
    fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        // The tick that panics is not in the replay, so a request passes.
        if !input.messages.is_empty() {
            return Ok(TickOutput::default());
        }
        panic!("planted-password was sent to 203.0.113.7:4000")
    }

    /// The test sends one ping. The tick gives up a late call, which then never runs, so
    /// the tick waits for this one however busy the machine is.
    fn deadline(&self) -> Option<Duration> {
        Some(WAITED_FOR)
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn report_traps(&mut self, _: &TrapSignal) {}
}

pub(crate) fn reports(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Set in the process that runs the test below alone.
pub(crate) const ALONE: &str = "OREWYN_CRASH_TEST_ALONE";

/// A config with secrets to redact, in `dir`, that writes its crash reports to `out`.
pub(crate) fn write_config(dir: &Path, out: &Path) -> std::path::PathBuf {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let file = dir.join("orewyn.toml");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         crash-report-dir = {:?}\n\
         [replay]\nrecord = true\npath = {:?}\n\
         [rcon]\nenabled = true\nport = 0\npassword = \"planted-password\"\n\
         [http]\nenabled = true\nport = 0\n\
         [plugins]\ndir = {:?}\n\
         [plugins.\"test:bomb\"]\npermissions.approved = [\"host:http/serve\"]\n\
         [worlds.\"orewyn:world\"]\n",
        out.display().to_string(),
        dir.join("run.orewynrpl").display().to_string(),
        dir.join("plugins").display().to_string(),
    );
    std::fs::write(&file, text).unwrap();
    let folder = dir.join("plugins/test.bomb");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("config.toml"),
        "webhook = \"planted-webhook\"\n",
    )
    .unwrap();
    file
}

/// Runs one test of this binary in a new process, with [`ALONE`] set to `value`.
pub(crate) fn run_alone(name: &str, value: &std::ffi::OsStr) -> std::process::ExitStatus {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(ALONE, value)
        .status()
        .unwrap()
}

/// Sends a request whose secrets the instance cannot know by name. The
/// stream is returned so that the request stays open.
async fn send_secrets(address: SocketAddr) -> TcpStream {
    let mut http = TcpStream::connect(address).await.unwrap();
    http.write_all(
        b"POST /test/bomb/planted-path?token=planted-query HTTP/1.1\r\nHost: localhost\r\n\
          X-Api-Key: planted-header\r\nContent-Length: 12\r\n\r\nplanted-body",
    )
    .await
    .unwrap();
    http
}

/// The replay holds the request of [`send_secrets`] and none of its secrets.
fn assert_request_hidden(recorded: &ReplayFile) {
    let requests: Vec<_> = recorded
        .ticks
        .iter()
        .flat_map(|t| t.inputs.iter().flat_map(Input::flat))
        .filter_map(|i| match i {
            Input::Http(request) => Some(request),
            _ => None,
        })
        .collect();
    let [request] = requests.as_slice() else {
        panic!("the last ticks hold the request, not {requests:?}")
    };
    // The prefix stays: a replay finds the plugin by it.
    assert_eq!(request.path, "/test/bomb/<redacted>");
    assert_eq!(request.query, "<redacted>");
    assert_eq!(request.body, b"<redacted>");
    assert_eq!(request.header("host"), Some("localhost"));
    assert_eq!(request.header("x-api-key"), Some("<redacted>"));
}

/// The crash reporter replaces the panic hook of the whole process. Under `cargo test` the
/// other tests share that process and keep their own hook there, so this test runs its body
/// in a process of its own.
#[tokio::test]
async fn a_panic_writes_a_redacted_report_with_the_replay() {
    if std::env::var_os(ALONE).is_none() {
        let name = "crash::a_panic_writes_a_redacted_report_with_the_replay";
        let status = run_alone(name, "1".as_ref());
        assert!(status.success(), "the test failed in its own process");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("crash-reports");
    let file = write_config(dir.path(), &out);
    let config = Config::load(&file).unwrap();
    let crashes = CrashReporter::new(&config);
    crashes.install();
    // Says when the hook is done, so that the report and the replay are whole.
    let report_hook = std::panic::take_hook();
    let written = std::sync::Arc::new(tokio::sync::Notify::new());
    let done = std::sync::Arc::clone(&written);
    std::panic::set_hook(Box::new(move |info| {
        report_hook(info);
        done.notify_one();
    }));
    let instance = Instance::start_with(&config, vec![Box::new(Bomb)])
        .await
        .inspect(count_ticks)
        .unwrap();
    crashes.watch(&instance);

    // Some ticks and a player, so that the replay holds a connection.
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    player.login("Dee", |_, _| {}).await.unwrap();
    player.configure(None).await.unwrap();
    player.join().await.unwrap();
    let _http = send_secrets(instance.http_addr().unwrap()).await;
    clock::sleep(Duration::from_millis(300)).await;
    let mut ping = TestClient::connect(instance.local_addr()).await.unwrap();
    let _ = ping.status().await;
    tokio::time::timeout(Duration::from_mins(1), written.notified())
        .await
        .expect("the panic is reported");
    // Back to the default hook, so that a failed assert prints as usual.
    drop(std::panic::take_hook());

    let names = reports(&out);
    let [replay, report] = names.as_slice() else {
        panic!("a report and a replay, not {names:?}")
    };
    let extension = |n: &str| Path::new(n).extension().map(std::ffi::OsStr::to_owned);
    assert_eq!(extension(replay), Some("orewynrpl".into()));
    assert_eq!(extension(report), Some("txt".into()));
    let text = std::fs::read_to_string(out.join(report)).unwrap();
    for part in [
        "version: ",
        "test:bomb",
        "panicked",
        "<redacted> was sent to <ip>",
        "port = 0",
        "backtrace:",
    ] {
        assert!(text.contains(part), "no {part:?} in {text}");
    }
    for secret in ["planted-password", "planted-webhook", "203.0.113.7"] {
        assert!(!text.contains(secret), "{secret} is in {text}");
    }

    let recorded = read(&std::fs::read(out.join(replay)).unwrap()).unwrap();
    let joined: Vec<_> = recorded
        .ticks
        .iter()
        .flat_map(|t| t.inputs.iter().flat_map(Input::flat))
        .filter_map(|i| match i {
            Input::Joined { connection, .. } => Some(connection.remote_ip),
            _ => None,
        })
        .collect();
    assert_eq!(joined.len(), 1, "the last ticks hold the join");
    assert!(joined.iter().all(std::net::IpAddr::is_unspecified));
    assert_request_hidden(&recorded);
    instance.shutdown().await;
}
