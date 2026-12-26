//! How long a second player waits to see a block that the first one breaks.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use crate::tools::testclient::{ClientError, Seen, TestClient};

/// The state ID of air.
const AIR: u32 = 0;
/// How long a broken block may take to vanish before it counts as one that stays.
const STAYS: Duration = Duration::from_secs(2);
/// How long the chunks of a new world may take.
const GENERATED: Duration = Duration::from_secs(60);

/// Joins as `name` and returns where the instance put the player in the end: it may move a
/// new player once the ground is there.
async fn player(
    addr: SocketAddr,
    name: &str,
) -> Result<(TestClient, (f64, f64, f64)), ClientError> {
    let mut client = TestClient::connect(addr).await?;
    client.login(name, |_, _| {}).await?;
    client.configure(None).await?;
    let mut position = client.join().await?.position;
    let deadline = Instant::now() + GENERATED;
    loop {
        let seen = client.next_seen(Duration::from_secs(2)).await?;
        if let Some(Seen::Teleport { position: to, .. }) = seen {
            position = to;
        } else if seen.is_none() && client.chunk_positions().len() >= 25 {
            return Ok((client, position));
        }
        if Instant::now() > deadline {
            return Err(ClientError::Unexpected(format!("{name}: no chunks")));
        }
    }
}

/// Reads for `time`, answering keep-alives and chunk batches.
async fn read(client: &mut TestClient, time: Duration) -> Result<(), ClientError> {
    client.pump_play(Instant::now() + time).await?;
    Ok(())
}

/// The blocks around the feet that a creative player reaches: three layers of 5 by 5.
fn floor([x, y, z]: [i32; 3]) -> impl Iterator<Item = [i32; 3]> {
    (1..=3).flat_map(move |down| {
        (-2..=2).flat_map(move |dx| (-2..=2).map(move |dz| [x + dx, y - down, z + dz]))
    })
}

/// Breaks up to `digs` blocks and returns how long each took to reach the second player, in
/// ascending order. The instance must be creative, with solid ground at its spawn.
///
/// # Errors
///
/// A player that cannot join, or a change that the second player does not see.
pub async fn measure(addr: SocketAddr, digs: usize) -> Result<Vec<Duration>, ClientError> {
    let (mut breaker, (x, y, z)) = player(addr, "Breaker").await?;
    let (mut watcher, _) = player(addr, "Watcher").await?;
    #[allow(clippy::cast_possible_truncation, reason = "a block position")]
    let feet = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
    let mut times = Vec::new();
    let mut sequence = 0_i32;
    for at in floor(feet) {
        if times.len() == digs {
            break;
        }
        // Both read on, so that neither stops answering keep-alives.
        read(&mut breaker, Duration::from_millis(1)).await?;
        // Air has nothing to break.
        if watcher
            .block_at(at[0], at[1], at[2])
            .is_none_or(|state| state == AIR)
        {
            continue;
        }
        sequence += 1;
        // Digs land at all points of a tick.
        let pause = 20 + u64::from(sequence.unsigned_abs()) * 13 % 50;
        read(&mut watcher, Duration::from_millis(pause)).await?;
        let from = Instant::now();
        breaker
            .dig(
                PlayerActionKind::StartDestroyBlock,
                at,
                BlockFace::Up,
                sequence,
            )
            .await?;
        if !watcher.wait_for_block(at, AIR, STAYS).await? {
            // Fluids and the like stay.
            continue;
        }
        times.push(from.elapsed());
    }
    times.sort_unstable();
    Ok(times)
}
