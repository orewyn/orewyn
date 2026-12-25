//! Records what a running instance sends to a client: a status ping, then a
//! login, configuration and some seconds of play. `cargo xtask capture`
//! runs it against the vanilla server.
//!
//! Usage: `capture <address> <output file> [seconds of play]`

#![allow(clippy::print_stderr, reason = "a command line tool talks to its user")]

use std::error::Error;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use orewyn::tools::testclient::{Captured, TestClient, write_capture};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: capture <address> <output file> [seconds of play]";
    let addr: SocketAddr = args.next().ok_or(usage)?.parse()?;
    let out = PathBuf::from(args.next().ok_or(usage)?);
    let seconds: u64 = args.next().map_or(Ok(10), |s| s.parse())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut frames = Vec::new();
    let result = runtime.block_on(record(addr, Duration::from_secs(seconds), &mut frames));
    write_capture(&out, &frames)?;
    eprintln!("wrote {} frames to {}", frames.len(), out.display());
    result
}

async fn record(
    addr: SocketAddr,
    play: Duration,
    frames: &mut Vec<Captured>,
) -> Result<(), Box<dyn Error>> {
    let mut client = TestClient::connect(addr).await?;
    client.record();
    let status = client.status().await;
    let ping = client.ping(1_234).await;
    frames.extend(client.take_recording());
    status?;
    ping?;

    let mut client = TestClient::connect(addr).await?;
    client.record();
    let result = async {
        client.login("Capture", |_, _| {}).await?;
        client.configure(None).await?;
        client.join().await?;
        client.keep_alive_for(play, true).await
    }
    .await;
    frames.extend(client.take_recording());
    eprintln!("play ended with {result:?}");
    result?;
    Ok(())
}
