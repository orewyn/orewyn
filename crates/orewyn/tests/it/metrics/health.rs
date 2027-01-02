//! The health listener, before the start ends, in play, with a hung tick and
//! during a stop.

use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::kernel::{PluginFault, PluginInstance, TickInput, TickOutput, TrapSignal};
use orewyn::plugin::host::{NativeContext, NativePlugin};
use orewyn::tools::testclient::TestClient;

use super::get;
use crate::common::clock;
use crate::common::ports::reserved;
use crate::crash::WAITED_FOR;

/// A native plugin that holds the start, one tick and the stop, each until the
/// test releases it. A test that fails drops the senders, which releases too.
struct Hold {
    start: Receiver<()>,
    tick: Receiver<()>,
    stop: Receiver<()>,
}

struct Releases {
    start: Sender<()>,
    tick: Sender<()>,
    stop: Sender<()>,
}

fn hold() -> (Box<Hold>, Releases) {
    let (start, start_held) = channel();
    let (tick, tick_held) = channel();
    let (stop, stop_held) = channel();
    let plugin = Hold {
        start: start_held,
        tick: tick_held,
        stop: stop_held,
    };
    (Box::new(plugin), Releases { start, tick, stop })
}

fn wait(held: &Receiver<()>) {
    let _ = held.recv_timeout(WAITED_FOR);
}

impl NativePlugin for Hold {
    fn manifest(&self) -> &'static str {
        "id = \"test:bomb\"\nversion = \"1.0.0\"\n\
         [provides]\n\"test:engine-collision/api\" = \"1.0.0\"\n\
         [events.\"orewyn:status/ping\"]\n"
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        wait(&self.start);
        Ok(self)
    }
}

impl PluginInstance for Hold {
    fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        if !input.decide.is_empty() {
            wait(&self.tick);
        }
        Ok(TickOutput::default())
    }

    fn deadline(&self) -> Option<Duration> {
        Some(WAITED_FOR)
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn report_traps(&mut self, _: &TrapSignal) {}
}

impl Drop for Hold {
    fn drop(&mut self) {
        wait(&self.stop);
    }
}

/// Asks `path` until the status and reason are `answer`.
pub(crate) async fn until(addr: SocketAddr, path: &str, status: &str, reason: &str) {
    let mut last = String::new();
    let asked = async {
        loop {
            // Nothing listens before the instance has begun to start.
            if tokio::net::TcpStream::connect(addr).await.is_ok() {
                last = get(addr, path).await;
                if last.starts_with(&format!("HTTP/1.1 {status} "))
                    && last.ends_with(&format!("\r\n\r\n{reason}\n"))
                {
                    return;
                }
            }
            clock::sleep(Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(120), asked).await;
    assert!(waited.is_ok(), "{path} is not {status} {reason}: {last}");
}

fn config(health: SocketAddr) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    Config::from_toml(&format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [health]\nenabled = true\nport = {}\nhung-after-ms = 1000\n\
         [worlds.\"orewyn:world\"]\n",
        health.port()
    ))
    .expect("test config is valid")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_health_paths_follow_the_start_a_hung_tick_and_the_stop() {
    let health = reserved();
    let config = config(health);
    let (plugin, release) = hold();
    let start = tokio::spawn(async move { Instance::start_with(&config, vec![plugin]).await });

    until(health, "/ready", "503", "starting").await;
    until(health, "/live", "200", "ok").await;
    assert!(!start.is_finished());
    release.start.send(()).unwrap();
    let instance = start.await.unwrap().unwrap();
    assert_eq!(instance.health_addr(), Some(health));
    until(health, "/ready", "200", "ok").await;
    until(health, "/live", "200", "ok").await;
    assert!(get(health, "/metrics").await.starts_with("HTTP/1.1 404"));

    // The tick that answers this ping does not end until it is released.
    let address = instance.local_addr();
    let ping = tokio::spawn(async move {
        let mut client = TestClient::connect(address).await.unwrap();
        client.status().await.unwrap();
    });
    until(health, "/live", "503", "tick hung").await;
    until(health, "/ready", "503", "tick hung").await;
    release.tick.send(()).unwrap();
    until(health, "/live", "200", "ok").await;
    ping.await.unwrap();

    let stop = tokio::spawn(instance.shutdown());
    until(health, "/ready", "503", "stopping").await;
    until(health, "/live", "200", "ok").await;
    assert!(!stop.is_finished());
    release.stop.send(()).unwrap();
    stop.await.unwrap();
    assert!(tokio::net::TcpStream::connect(health).await.is_err());
}
