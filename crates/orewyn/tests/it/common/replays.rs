//! Records every instance of a test in memory and, when the test fails,
//! writes the recording where `cargo xtask replay` finds it.
//!
//! The files are `target/replays/<test>.orewynrpl`, the config as
//! `<test>.toml` and a copy of the plugin packages and folders in `<test>-plugins/`.

use crate::common::clock;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};
use std::thread::ThreadId;

use orewyn::config::Config;
use orewyn::kernel::replay::{MemorySink, RecordingRequest};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

struct Saved {
    thread: ThreadId,
    sink: MemorySink,
    config_text: String,
    plugins_dir: PathBuf,
    natives: bool,
}

static SAVED: Mutex<Vec<Saved>> = Mutex::new(Vec::new());
static HOOK: Once = Once::new();

/// Where the replays of failed tests go.
pub fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/replays")
}

/// A recording in memory for the instance that this test thread starts.
pub fn capture(
    config: &Config,
    config_text: &str,
    plugins_dir: &Path,
    natives: bool,
) -> RecordingRequest {
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            save_failed();
        }));
    });
    let sink = MemorySink::new();
    let mut header = orewyn::instance::replay::header(config);
    header.full = true;
    if let Ok(mut saved) = SAVED.lock() {
        saved.push(Saved {
            thread: std::thread::current().id(),
            sink: sink.clone(),
            config_text: config_text.to_owned(),
            plugins_dir: plugins_dir.to_owned(),
            natives,
        });
    }
    RecordingRequest {
        sink: Box::new(sink.writer()),
        header,
    }
}

/// Writes the recordings of the thread that panics.
fn save_failed() {
    let me = std::thread::current();
    let name: String = me
        .name()
        .unwrap_or("test")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let Ok(saved) = SAVED.lock() else { return };
    let mine = saved.iter().filter(|s| s.thread == me.id());
    for (n, s) in mine.enumerate() {
        let stem = if n == 0 {
            name.clone()
        } else {
            format!("{name}-{}", n + 1)
        };
        if let Err(e) = write(&stem, s) {
            eprintln!("could not write the replay of {stem}: {e}");
        }
    }
}

fn write(stem: &str, s: &Saved) -> std::io::Result<()> {
    let dir = out_dir();
    std::fs::create_dir_all(&dir)?;
    let plugins = dir.join(format!("{stem}-plugins"));
    std::fs::create_dir_all(&plugins)?;
    if s.plugins_dir.is_dir() {
        copy(&s.plugins_dir, &plugins)?;
    }
    let text = s.config_text.replace(
        &s.plugins_dir.display().to_string(),
        &plugins.display().to_string(),
    );
    let (replay, config) = (
        dir.join(format!("{stem}.orewynrpl")),
        dir.join(format!("{stem}.toml")),
    );
    std::fs::write(&config, text)?;
    std::fs::write(&replay, s.sink.bytes())?;
    eprintln!("replay of this test: {}", replay.display());
    if s.natives {
        // The command line cannot start them; nextest prints how to run the test again.
        eprintln!("the test used native plugins; replay it from a test that starts them");
    } else {
        eprintln!(
            "run it again with: cargo xtask replay {} --config {} --full",
            replay.display(),
            config.display()
        );
    }
    Ok(())
}

/// Copies the folder `from` and all that it holds to `to`.
pub fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)?.flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// One player joins, pings the list twice and leaves.
pub async fn traffic(addr: std::net::SocketAddr) {
    for _ in 0..2 {
        let mut c = TestClient::connect(addr).await.unwrap();
        c.status().await.unwrap();
    }
    let mut c = TestClient::connect(addr).await.unwrap();
    let outcome = c.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    c.configure(None).await.unwrap();
    c.join().await.unwrap();
    let mut s = TestClient::connect(addr).await.unwrap();
    s.status().await.unwrap();
    drop(c);
    clock::sleep(std::time::Duration::from_millis(200)).await;
}

pub fn motd_plugin() -> super::plugins::Dir {
    super::plugins::stage(&[(
        "orewyn_test_behaviors",
        &[super::plugins::pings(
            "test:fields/motd",
            &["motd"],
            &[],
            "",
        )],
    )])
}
