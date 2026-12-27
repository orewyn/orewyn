//! Joins as `Capture`, uses the empty map that the console gives it and writes the colours of
//! the map that it is then sent. `cargo xtask map-record` runs it against the vanilla server.
//!
//! Usage: `hold_map <address> <output file> <seconds of play>`

#![allow(clippy::print_stderr, reason = "a command line tool talks to its user")]

use std::error::Error;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{MapPicture, Seen, TestClient};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: hold_map <address> <output file> <seconds of play>";
    let addr: SocketAddr = args.next().ok_or(usage)?.parse()?;
    let out = PathBuf::from(args.next().ok_or(usage)?);
    let seconds: u64 = args.next().ok_or(usage)?.parse()?;
    let mut client = TestClient::connect(addr).await?;
    client.login("Capture", |_, _| {}).await?;
    client.configure(None).await?;
    client.join().await?;
    // The console moves the player and gives the map in this time.
    client.seen_for(Duration::from_secs(8)).await?;
    client.use_item(InteractionHand::MainHand, (0.0, 0.0), 1).await?;
    let mut picture = MapPicture::default();
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        for seen in client.seen_for(Duration::from_millis(500)).await? {
            if let Seen::MapData(update) = seen {
                picture.apply(&update);
            }
        }
    }
    std::fs::write(out, picture.to_text())?;
    Ok(())
}
