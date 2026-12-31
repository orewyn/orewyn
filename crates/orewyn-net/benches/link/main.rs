//! The cost of a message over the link: two endpoints on loopback with mTLS.
//! `cargo bench -p orewyn-net --bench link`. CPU time is that of the whole
//! process, both ends, read from `/proc`, so it runs on Linux only.

mod records;

use std::error::Error;
use std::io::Write as _;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::Duration;

use orewyn_model::clock::{Clock as _, SystemClock};
use orewyn_net::link::{
    Identity, InstanceName, Limits, Link, Listener, Role, Version, Versions, certs, connect,
};

const MESSAGES: u32 = 100_000;
/// Clock ticks a second of `/proc`, fixed by the kernel's user interface.
const TICKS: u32 = 100;

type Failed = Box<dyn Error + Send + Sync>;

/// The CPU time that the process has used.
fn cpu() -> Result<Duration, Failed> {
    let stat = std::fs::read_to_string("/proc/self/stat")?;
    let after_name = stat.rsplit_once(')').ok_or("no process name")?.1;
    let used: u32 = after_name
        .split_whitespace()
        .skip(11)
        .take(2)
        .map(str::parse::<u32>)
        .sum::<Result<_, _>>()?;
    Ok(Duration::from_secs(1) * used / TICKS)
}

fn identity(dir: &std::path::Path, name: &str, role: Role) -> Result<Identity, Failed> {
    let name: InstanceName = name.parse()?;
    certs::issue(dir, &name, role, 1, &SystemClock)?;
    Ok(Identity::load(dir, &name)?)
}

/// A link from one end to the other, through `relay` if there is one.
async fn open(relay: Option<&records::Relay>) -> Result<(Link, Link), Failed> {
    let dir = tempfile::tempdir()?;
    certs::create_ca(dir.path(), &SystemClock)?;
    let lobby = identity(dir.path(), "lobby", Role::Game)?;
    let proxy = identity(dir.path(), "proxy-1", Role::Proxy)?;
    let versions = Versions {
        oldest: Version(1),
        current: Version(1),
    };
    let any: SocketAddr = "127.0.0.1:0".parse()?;
    let limits = Limits::default();
    let listener = Listener::bind(any, &lobby, &[Role::Proxy], versions, limits).await?;
    let mut addr = listener.local_addr()?;
    if let Some(relay) = relay {
        addr = relay.to(addr).await?;
    }
    let dial = connect(addr, &proxy, lobby.name(), Role::Game, versions, limits);
    let accept = async { listener.accept().await?.handshake().await };
    let (dialled, accepted) = tokio::join!(dial, accept);
    Ok((dialled?, accepted?))
}

/// Sends [`MESSAGES`] messages of `size` bytes and takes them at the other end.
async fn burst(from: Link, to: Link, size: usize) -> Result<(), Failed> {
    let (sender, _unused) = from.split();
    let (_idle, mut receiver) = to.split();
    let message = vec![7_u8; size];
    let sending = tokio::spawn(async move {
        for _ in 0..MESSAGES {
            sender.send(message.clone()).await?;
        }
        Ok::<_, Failed>(sender)
    });
    for _ in 0..MESSAGES {
        receiver.recv().await?.ok_or("the link closed early")?;
    }
    sending.await??;
    Ok(())
}

async fn measure(size: usize) -> Result<(), Failed> {
    let (from, to) = open(None).await?;
    let (started, used) = (SystemClock.now(), cpu()?);
    burst(from, to, size).await?;
    let took = SystemClock.now().saturating_duration_since(started);
    let used = cpu()?.saturating_sub(used);
    // A second burst through a relay counts the records, so that the relay's
    // own work is not in the CPU time.
    let relay = records::Relay::default();
    let (from, to) = open(Some(&relay)).await?;
    let before = relay.records.load(Ordering::SeqCst);
    burst(from, to, size).await?;
    let records = relay.records.load(Ordering::SeqCst).saturating_sub(before);
    writeln!(
        std::io::stdout(),
        "{size} B: {:.0} messages/s, {:.2} us CPU/message, {:.3} records/message",
        f64::from(MESSAGES) / took.as_secs_f64(),
        used.as_secs_f64() * 1e6 / f64::from(MESSAGES),
        f64::from(records) / f64::from(MESSAGES),
    )?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Failed> {
    for size in [64, 16 * 1024] {
        measure(size).await?;
    }
    Ok(())
}
