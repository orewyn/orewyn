//! One simulated player: a task that runs its plan against the instance.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::tools::testclient::{ClientError, TestClient};

use super::observed::{CodecFailure, PlayerReport};
use crate::tools::bench::rng::SplitMix64;
use crate::tools::bench::schedule::{Action, Plan};

/// The length of a tick.
pub const TICK: Duration = Duration::from_millis(50);

/// What every player of a run shares.
#[derive(Clone, Copy)]
pub struct Shared {
    pub addr: SocketAddr,
    pub start: Instant,
    pub end: Instant,
    pub verify: bool,
}

mod stroll;
struct Player {
    plan: Plan,
    shared: Shared,
    client: Option<TestClient>,
    report: PlayerReport,
    /// A join that ran long makes the steps due meanwhile late through no
    /// fault of the swarm: they do not count as slip.
    floor: Instant,
    pings: Vec<tokio::task::JoinHandle<PlayerReport>>,
    /// How many moves of a flight or a stroll so far.
    flown: u32,
}

/// Runs `plan` until the end of the run and reports what it saw.
pub async fn run(plan: Plan, shared: Shared) -> PlayerReport {
    let mut p = Player {
        plan,
        shared,
        client: None,
        report: PlayerReport::default(),
        floor: shared.start,
        pings: Vec::new(),
        flown: 0,
    };
    let actions = std::mem::take(&mut p.plan.actions);
    for (tick, action) in actions {
        let due = shared.start + TICK * tick;
        p.wait_until(due).await;
        p.report
            .slip
            .push(Instant::now().saturating_duration_since(due.max(p.floor)));
        p.act(action).await;
    }
    p.wait_until(shared.end).await;
    let mut report = p.report;
    for h in p.pings {
        if let Ok(r) = h.await {
            report.status_ok += r.status_ok;
            report.status_failed.extend(r.status_failed);
            report.status_latency.extend(r.status_latency);
            report.codec.extend(r.codec);
            report.failed |= r.failed;
        }
    }
    report
}

impl Player {
    /// Reads packets, if connected, until `due`.
    async fn wait_until(&mut self, due: Instant) {
        let Some(client) = self.client.as_mut() else {
            tokio::time::sleep_until(tokio::time::Instant::from_std(due)).await;
            return;
        };
        match client.pump_play(due).await {
            Ok(seen) => {
                self.report.keep_alives += u64::from(seen.keep_alives);
                self.report.packets += u64::from(seen.packets);
                if seen.closed {
                    self.client = None;
                    self.report
                        .disconnected
                        .push(seen.reason.unwrap_or_else(|| "connection closed".into()));
                }
            }
            Err(e) => self.fail(&e),
        }
    }

    async fn act(&mut self, action: Action) {
        match action {
            Action::Join { cycle } => self.join(cycle).await,
            Action::Leave => {
                if self.client.take().is_some() {
                    self.report.left = true;
                }
            }
            Action::Ping => {
                let (addr, verify) = (self.shared.addr, self.shared.verify);
                let name = self.plan.name(0);
                self.pings.push(tokio::spawn(ping(addr, verify, name)));
            }
            Action::Send {
                packet,
                seed,
                burst,
            } => {
                let name = crate::tools::testclient::SEND_NAMES
                    .get(packet)
                    .copied()
                    .unwrap_or("client-tick-end");
                let mut rng = SplitMix64::new(seed);
                for _ in 0..burst {
                    self.send(name, rng.next_u64()).await;
                }
            }
            Action::Move {
                fly: blocks @ 1..,
                spread,
                ..
            } => self.fly(blocks, spread).await,
            Action::Move { stroll: true, .. } => self.stroll().await,
            Action::Move {
                seed, spread: 0, ..
            } => self.send("move-pos-rot", seed).await,
            Action::Move { seed, spread, .. } => self.walk_home(seed, spread).await,
        }
    }

    /// One more step of a flight along x, in the lane of this player (`spread` blocks of z for
    /// each index), `blocks` further from the start than the step before.
    async fn fly(&mut self, blocks: u32, spread: u32) {
        self.flown += 1;
        let lane =
            f64::from(spread) * f64::from(u32::try_from(self.plan.index).unwrap_or(u32::MAX));
        let x = f64::from(blocks) * f64::from(self.flown);
        let Some(c) = self.client.as_mut() else {
            return;
        };
        if let Err(e) = c.move_to(x, 64.0, lane).await {
            self.fail(&e);
        }
    }

    /// A step of the walk around the home of this player: `spread` blocks
    /// along x for each index.
    async fn walk_home(&mut self, seed: u64, spread: u32) {
        let home =
            f64::from(spread) * f64::from(u32::try_from(self.plan.index).unwrap_or(u32::MAX));
        let near =
            |shift: u32| f64::from(u32::try_from((seed >> shift) & 0xffff).unwrap_or(0)) / 64.0;
        let Some(c) = self.client.as_mut() else {
            return;
        };
        if let Err(e) = c.move_to(home + near(0), 64.0 + near(16), near(32)).await {
            self.fail(&e);
        }
    }

    async fn send(&mut self, name: &str, seed: u64) {
        let Some(c) = self.client.as_mut() else {
            return;
        };
        if let Err(e) = c.send_named(name, seed).await {
            self.fail(&e);
        }
    }

    async fn join(&mut self, cycle: u32) {
        let name = self.plan.name(cycle);
        let started = Instant::now();
        let mut client = match TestClient::connect(self.shared.addr).await {
            Ok(c) => c,
            Err(e) => return self.refuse(&e),
        };
        if self.shared.verify {
            client.verify_codecs();
        }
        match client.join_offline(&name).await {
            Ok(()) => {
                self.report.reached_play = true;
                self.report.join_latency.push(started.elapsed());
                self.client = Some(client);
            }
            Err(e) => self.refuse(&e),
        }
        self.floor = Instant::now();
    }

    fn refuse(&mut self, e: &ClientError) {
        if let ClientError::Codec(what) = e {
            self.report.codec.push(CodecFailure {
                player: self.plan.name(0),
                what: what.clone(),
            });
        }
        self.report.refused.push(e.to_string());
    }

    fn fail(&mut self, e: &ClientError) {
        if let ClientError::Codec(what) = e {
            self.report.codec.push(CodecFailure {
                player: self.plan.name(0),
                what: what.clone(),
            });
        }
        self.report.failed = true;
        self.report.disconnected.push(e.to_string());
        self.client = None;
    }
}

/// How many times a ping asks again after a reset.
const PING_TRIES: u32 = 5;

/// A status request and ping on a new connection. A burst of connects can
/// overflow the accept queue of a small machine, which resets some of them
/// before the instance sees them; a client that is reset asks again, as a
/// server list does.
async fn ping(addr: SocketAddr, verify: bool, name: String) -> PlayerReport {
    let mut r = PlayerReport::default();
    for attempt in 1..=PING_TRIES {
        let result = async {
            let mut c = TestClient::connect(addr).await?;
            if verify {
                c.verify_codecs();
            }
            c.status_and_ping().await
        }
        .await;
        match result {
            Ok((status, _)) => {
                r.status_ok += 1;
                r.status_latency.push(status);
                return r;
            }
            Err(ClientError::Codec(what)) => {
                r.codec.push(CodecFailure { player: name, what });
                return r;
            }
            Err(e) if attempt == PING_TRIES => r.status_failed.push(e.to_string()),
            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
    r
}
