//! The clock of the instances under test. It is a real one, unless a test calls [`hurry`]:
//! then it runs [`SPEED`] times as fast, a wait lasts as many ticks as it would at 20 a
//! second, and the ticks of a wait run one after the other without a pause (ADR-2652).

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::kernel::KernelStats;
use orewyn::tools::testclient::{ClientError, Effected, Fought, Other, Seen, TestClient};

use super::movement::PATIENCE;

thread_local! {
    /// The clock of the instance that the test on this thread started last.
    static CLOCK: RefCell<Option<Arc<KernelStats>>> = const { RefCell::new(None) };
    /// Whether the test on this thread runs on the fast clock.
    static HURRIED: Cell<bool> = const { Cell::new(false) };
}

/// How long packets on the way get before the ticks of a wait start, and after them.
const ARRIVE: Duration = Duration::from_millis(30);

/// How many times as fast as 20 ticks a second a hurried test runs.
const SPEED: u32 = 5;

/// The least a wait lasts: what is sent in a tick still has to arrive.
const LEAST: Duration = Duration::from_millis(100);

/// Runs the instances that this test starts from now on on the fast clock. Only for a test
/// that waits for timers of the game and asserts nothing about how long they take.
pub fn hurry() {
    HURRIED.set(true);
}

/// `config` with the clock of the test.
pub fn fast(mut config: Config) -> Config {
    if HURRIED.get() {
        config.tick_length /= SPEED;
    }
    config
}

/// How long `ms` milliseconds of game time take.
pub fn game(ms: u64) -> Duration {
    (Duration::from_millis(ms) / SPEED).max(LEAST)
}

/// The waits of this test count the ticks of `instance` from now on.
pub fn count_ticks(instance: &Instance) {
    CLOCK.set(HURRIED.get().then(|| instance.kernel_stats()));
}

/// Waits until `instance` has run `ticks` more ticks, for a cooldown that the game counts in
/// ticks: a busy machine takes longer for them than the clock says.
pub async fn ticks_pass(instance: &Instance, ticks: u64) {
    let until = instance.kernel_stats().ticks() + ticks;
    let deadline = tokio::time::Instant::now() + super::movement::PATIENCE;
    while instance.kernel_stats().ticks() < until {
        assert!(tokio::time::Instant::now() < deadline, "no {ticks} ticks");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// What `read` gathers of the client in `ms` milliseconds of game time.
pub async fn during<T>(
    client: &mut TestClient,
    ms: u64,
    mut read: impl AsyncFnMut(&mut TestClient, Duration) -> Result<Vec<T>, ClientError>,
) -> Vec<T> {
    let Some(clock) = CLOCK.with_borrow(Clone::clone) else {
        return read(client, Duration::from_millis(ms)).await.unwrap();
    };
    let mut got = read(client, ARRIVE).await.unwrap();
    let (ticks, began, busy) = (ms / 50, clock.ticks(), clock.busy());
    let until = began + ticks;
    clock.pace().skip(ticks);
    let deadline = tokio::time::Instant::now() + game(ms) * 2;
    while clock.ticks() < until && tokio::time::Instant::now() < deadline {
        got.extend(read(client, Duration::from_millis(10)).await.unwrap());
    }
    got.extend(read(client, ARRIVE).await.unwrap());
    keeps_twenty_a_second(clock.ticks() - began, clock.busy().saturating_sub(busy));
    got
}

/// Fails a test whose ticks take over 50 ms each on average, too long for 20 a second. It
/// averages a second of game time or more, so that one slow tick, such as the first use of
/// something in an unoptimised build, fails nothing.
fn keeps_twenty_a_second(ticks: u64, busy: Duration) {
    let Some(ticks) = u32::try_from(ticks).ok().filter(|&t| t >= 20) else {
        return;
    };
    let tick = busy / ticks;
    assert!(tick <= Duration::from_millis(50), "a tick took {tick:?}");
}

/// Waits until `instance` has run `n` more ticks, for a timer of the game that nothing shows,
/// such as how long a dig takes. A busy machine only makes this wait longer.
pub async fn ticks(instance: &Instance, n: u64) {
    let clock = instance.kernel_stats();
    let until = clock.ticks() + n;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while clock.ticks() < until {
        assert!(tokio::time::Instant::now() < deadline, "no {n} ticks");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The waits of a client, in game time: `time` at 20 ticks a second.
pub trait InGame {
    async fn others_in(&mut self, time: Duration) -> Result<Vec<Other>, ClientError>;
    async fn seen_in(&mut self, time: Duration) -> Result<Vec<Seen>, ClientError>;
    async fn effected_in(&mut self, time: Duration) -> Result<Vec<Effected>, ClientError>;
    async fn fought_in(&mut self, time: Duration) -> Result<Vec<Fought>, ClientError>;
}

impl InGame for TestClient {
    async fn others_in(&mut self, time: Duration) -> Result<Vec<Other>, ClientError> {
        let read = async |c: &mut Self, time| c.others_for(time).await;
        Ok(during(self, millis(time), read).await)
    }

    async fn seen_in(&mut self, time: Duration) -> Result<Vec<Seen>, ClientError> {
        let read = async |c: &mut Self, time| c.seen_for(time).await;
        Ok(during(self, millis(time), read).await)
    }

    async fn effected_in(&mut self, time: Duration) -> Result<Vec<Effected>, ClientError> {
        let read = async |c: &mut Self, time| c.effected_for(time).await;
        Ok(during(self, millis(time), read).await)
    }

    async fn fought_in(&mut self, time: Duration) -> Result<Vec<Fought>, ClientError> {
        let read = async |c: &mut Self, time| c.fought_for(time).await;
        Ok(during(self, millis(time), read).await)
    }
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}
