use std::sync::Arc;

use super::*;
use crate::clock::SystemClock;
use crate::instance::health::Probe;
use crate::kernel::KernelStats;

/// Every message that arrives within `time`.
async fn heard(socket: &UnixDatagram, time: Duration) -> Vec<String> {
    clock::sleep(time).await;
    let mut buffer = [0; 256];
    std::iter::from_fn(|| {
        let n = socket.recv(&mut buffer).ok()?;
        Some(String::from_utf8_lossy(&buffer[..n]).into_owned())
    })
    .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hung_tick_ends_the_watchdog_messages() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("notify");
    let socket = UnixDatagram::bind(&path)?;
    socket.set_nonblocking(true)?;
    let every = Duration::from_millis(20);
    let systemd = Systemd::new(path.as_os_str(), Some(every))?;
    let state = Arc::new(State::default());
    // A tick loop that never turns.
    state.started(Probe::Ticks(Arc::new(KernelStats::default())));
    let (reported, stop) = (Arc::clone(&state), CancellationToken::new());
    let cancelled = stop.clone();
    let task = tokio::spawn(async move {
        systemd.report(&reported, &cancelled, &SystemClock).await;
    });

    let alive = heard(&socket, every * 5).await;
    anyhow::ensure!(alive.iter().any(|m| m == "WATCHDOG=1"), "{alive:?}");

    let mut beat = None;
    state.sample(&mut beat, every, &SystemClock);
    clock::sleep(every * 2).await;
    state.sample(&mut beat, every, &SystemClock);
    heard(&socket, every * 2).await;
    let hung = heard(&socket, every * 5).await;
    anyhow::ensure!(!hung.iter().any(|m| m == "WATCHDOG=1"), "{hung:?}");

    stop.cancel();
    task.await?;
    Ok(())
}

#[test]
fn the_watchdog_of_another_process_is_not_answered() {
    let usec = || Some(OsString::from("4000000"));
    let mine = OsString::from(std::process::id().to_string());
    assert_eq!(watchdog(usec(), None), Some(Duration::from_secs(2)));
    assert_eq!(watchdog(usec(), Some(mine)), Some(Duration::from_secs(2)));
    assert_eq!(watchdog(usec(), Some("1".into())), None);
    assert_eq!(watchdog(None, None), None);
}
