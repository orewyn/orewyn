//! A simulated player who watches which chunks arrive, and flies.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::tools::testclient::{ClientError, LoginOutcome, TestClient};

use crate::tools::bench::error::BenchError;
use crate::tools::bench::swarm::TICK;

/// Chunks per tick that the player asks for: the most vanilla sends.
const CHUNK_RATE: f32 = 64.0;
/// Blocks the player flies each tick. Vanilla rejects 10 or more in one of its
/// ticks, so this leaves room for two moves to arrive in the same tick.
const FLIGHT_SPEED: f64 = 4.0;
/// How long no new chunk means that the view is complete.
const QUIET: Duration = Duration::from_secs(3);
/// How long a view may take.
const LIMIT: Duration = Duration::from_mins(15);

/// What one pump brought.
struct Heard {
    new_chunk: bool,
    teleported: bool,
}

/// When a view arrived.
#[derive(Debug, Clone, Copy)]
pub struct Arrived {
    /// When every chunk within the radius was there.
    pub square: Instant,
    /// When the last new chunk arrived.
    pub last: Instant,
}

/// A player in play.
pub struct Viewer {
    client: TestClient,
    position: (f64, f64, f64),
    /// Every chunk received so far.
    pub seen: BTreeSet<(i32, i32)>,
}

fn failed(e: &ClientError) -> BenchError {
    BenchError::Instance(format!("the player failed: {e}"))
}

/// The chunk of a block coordinate.
fn chunk(block: f64) -> i32 {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "positions are a few thousand blocks"
    )]
    let block = block.floor() as i32;
    block >> 4
}

impl Viewer {
    /// Joins as `name`.
    ///
    /// # Errors
    ///
    /// Fails if the join fails.
    pub async fn join(addr: SocketAddr, name: &str) -> Result<Self, BenchError> {
        let mut client = TestClient::connect(addr).await.map_err(|e| failed(&e))?;
        client.set_chunk_rate(CHUNK_RATE);
        let login = client
            .login(name, |_, _| {})
            .await
            .map_err(|e| failed(&e))?;
        if let LoginOutcome::Disconnected(why) = login {
            return Err(BenchError::Instance(format!("login refused: {why}")));
        }
        client.configure(None).await.map_err(|e| failed(&e))?;
        let joined = client.join().await.map_err(|e| failed(&e))?;
        Ok(Self {
            client,
            position: joined.position,
            seen: BTreeSet::new(),
        })
    }

    /// The chunk the player is in.
    #[must_use]
    pub fn chunk(&self) -> (i32, i32) {
        (chunk(self.position.0), chunk(self.position.2))
    }

    /// Reads packets for `time`.
    async fn pump(&mut self, time: Duration) -> Result<Heard, BenchError> {
        let seen = self
            .client
            .pump_play(Instant::now() + time)
            .await
            .map_err(|e| failed(&e))?;
        if seen.closed {
            return Err(BenchError::Instance(format!(
                "disconnected: {:?}",
                seen.reason
            )));
        }
        let before = self.seen.len();
        self.seen.extend(self.client.chunk_positions());
        Ok(Heard {
            new_chunk: self.seen.len() > before,
            teleported: seen.teleports > 0,
        })
    }

    fn holds_square(&self, radius: i32) -> bool {
        let (cx, cz) = self.chunk();
        let held: BTreeSet<_> = self.client.chunk_positions().into_iter().collect();
        (-radius..=radius).all(|x| (-radius..=radius).all(|z| held.contains(&(cx + x, cz + z))))
    }

    /// Waits for every chunk within `radius`, then until no more arrive.
    ///
    /// # Errors
    ///
    /// Fails if the chunks do not arrive in time.
    pub async fn view(&mut self, radius: i32) -> Result<Arrived, BenchError> {
        let began = Instant::now();
        let mut last = began;
        let mut square = None;
        while square.is_none() || last.elapsed() < QUIET {
            if self.pump(TICK).await?.new_chunk {
                last = Instant::now();
            }
            if square.is_none() && self.holds_square(radius) {
                square = Some(Instant::now());
                last = Instant::now();
            }
            if began.elapsed() > LIMIT {
                return Err(BenchError::Instance(format!(
                    "no complete view around chunk {:?} within {LIMIT:?}",
                    self.chunk()
                )));
            }
        }
        Ok(Arrived {
            square: square.unwrap_or(last),
            last,
        })
    }

    /// Flies along x for `ticks` ticks.
    ///
    /// # Errors
    ///
    /// Fails if the connection ends.
    pub async fn fly(&mut self, ticks: u32) -> Result<(), BenchError> {
        for _ in 0..ticks {
            self.position.0 += FLIGHT_SPEED;
            let (x, y, z) = self.position;
            self.client.move_to(x, y, z).await.map_err(|e| failed(&e))?;
            // Vanilla disconnects a client that sends two positions in one tick.
            let end = self.client.send_named("client-tick-end", 0).await;
            end.map_err(|e| failed(&e))?;
            let teleported = self.pump(TICK).await?.teleported;
            if teleported {
                return Err(BenchError::Instance(
                    "the server rejected the flight".into(),
                ));
            }
        }
        Ok(())
    }

    /// Stays until `stop` is set.
    ///
    /// # Errors
    ///
    /// Fails if the connection ends before.
    pub async fn stay(mut self, stop: Arc<AtomicBool>) -> Result<(), BenchError> {
        while !stop.load(Ordering::Relaxed) {
            self.pump(TICK).await?;
        }
        Ok(())
    }
}
