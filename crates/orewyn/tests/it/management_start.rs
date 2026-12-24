//! The management protocol of an instance that is still starting.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::net::SocketAddr;
use std::sync::mpsc;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::kernel::PluginInstance;
use orewyn::plugin::host::{Idle, NativeContext, NativeFoundation};

use crate::common;
use crate::management::table;
use crate::management_state::until;
use common::management::{Client, connect};

/// A foundation that holds up the start until it is let go.
struct Slow(mpsc::Receiver<()>);

impl NativeFoundation for Slow {
    fn manifest(&self) -> &'static str {
        "id = \"test:slow\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
         [provides]\n\"test:greeter/api\" = \"1.0.0\"\n"
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        self.0.recv().map_err(|e| e.to_string())?;
        Ok(Box::new(Idle))
    }
}

async fn connect_soon(addr: SocketAddr) -> Client {
    for _ in 0..200 {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            return connect(addr).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the protocol never listened");
}

#[tokio::test(flavor = "multi_thread")]
async fn before_the_start_only_the_status_and_discovery_answer() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let management = table("").replace("port = 0", &format!("port = {port}"));
    let toml = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n{management}\
         [worlds.\"orewyn:world\"]\n"
    );
    let config = Config::from_toml(&toml).unwrap();
    let (release, held) = mpsc::channel();
    let start =
        tokio::spawn(
            async move { Instance::start_with(&config, vec![Box::new(Slow(held))]).await },
        );
    let mut client = connect_soon(SocketAddr::from(([127, 0, 0, 1], port))).await;
    let status = client.call("server/status").await["result"].clone();
    assert_eq!(status["started"], false);
    assert!(status["players"].is_null(), "{status}");
    let discovered = client.call("rpc.discover").await["result"].clone();
    assert!(discovered["methods"].is_array());
    let refused = client.call("server/stop").await["error"].clone();
    assert_eq!(refused["code"], -32600);
    assert_eq!(
        refused["data"],
        "Method cannot be dispatched pre server initialization: server/stop"
    );
    release.send(()).unwrap();
    let instance = start.await.unwrap().unwrap();
    until(&mut client, "server/started").await;
    assert_eq!(
        client.call("server/status").await["result"]["started"],
        true
    );
    instance.shutdown().await;
}
