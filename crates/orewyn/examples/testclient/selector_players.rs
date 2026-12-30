//! Keeps players on a running instance, for `cargo xtask selector-record`. They join in the
//! order given and stay until the process is stopped.
//!
//! Usage: `selector_players <address> <name>...`

use std::error::Error;
use std::net::SocketAddr;
use std::time::Duration;

use orewyn::clock::{self, Clock as _, SystemClock};
use orewyn::tools::testclient::TestClient;

/// How long one call reads packets before the next.
const PUMP: Duration = Duration::from_mins(1);

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: selector_players <address> <name>...";
    let addr: SocketAddr = args.next().ok_or(usage)?.parse()?;
    let names: Vec<String> = args.collect();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut players = Vec::new();
        for name in names {
            let mut client = TestClient::connect(addr).await?;
            client.join_offline(&name).await?;
            players.push(tokio::spawn(async move {
                loop {
                    let seen = client.pump_play(SystemClock.now() + PUMP).await;
                    if seen.is_err() || seen.is_ok_and(|s| s.closed) {
                        return;
                    }
                }
            }));
            // The next player joins after this one, so the order is fixed.
            clock::sleep(Duration::from_secs(1)).await;
        }
        for player in players {
            player.await?;
        }
        Ok(())
    })
}
