//! A client that repeats the moves of a recorded [walk](super::traces).

#![allow(clippy::unwrap_used, reason = "test setup fails loudly")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use orewyn::tools::testclient::protocol::generated::play::serverbound::{
    MovePlayerPos, MovePlayerPosRot, MovePlayerRot, MovePlayerStatusOnly,
};
use orewyn::tools::testclient::protocol::generated::types::MoveFlags;
use orewyn::tools::testclient::{Seen, TestClient};
use tokio::sync::Semaphore;

use super::traces::Tick;

/// The time between two moves: twice the pace of a client, so that a tick
/// gets more than one, as it does on a late connection.
const PACE: Duration = Duration::from_millis(25);
/// The client sends a position again after this many ticks without one.
const REMIND: u32 = 20;
/// The least square of a distance that the client sends.
const SENT: f64 = 2.0e-4 * 2.0e-4;

/// Sends the moves as the vanilla client does: a position when it changed,
/// a rotation when it changed, and nothing for a tick without either. Gives
/// what the client saw, each with the number of moves before it.
pub async fn walk_as_vanilla(client: &mut TestClient, moves: &[Tick]) -> Vec<(usize, Seen)> {
    let mut got = Vec::new();
    let mut last: Option<Tick> = None;
    let (mut sent, mut quiet) = ([f64::NAN; 3], 0);
    let mut due = Instant::now();
    for (i, t) in moves.iter().enumerate() {
        // A client that was held up does not send what it missed in one burst:
        // that many moves in a tick look like a player who is too fast.
        due = (due + PACE).max(Instant::now() + PACE);
        let left = due.saturating_duration_since(Instant::now());
        let seen = client.seen_for(left).await.unwrap();
        got.extend(seen.into_iter().map(|s| (i, s)));
        let was = last.unwrap_or(Tick {
            sprint: false,
            sneak: false,
            glide: false,
            ..*t
        });
        if t.sneak != was.sneak {
            client.sneak(t.sneak).await.unwrap();
        }
        if t.sprint != was.sprint {
            client.sprint(t.sprint).await.unwrap();
        }
        if t.glide && !was.glide {
            client.glide().await.unwrap();
        }
        let far: f64 = t.pos.iter().zip(sent).map(|(a, b)| (a - b) * (a - b)).sum();
        quiet += 1;
        let went = far > SENT || far.is_nan() || quiet >= REMIND;
        #[expect(clippy::float_cmp, reason = "the client compares the same bits")]
        let turned = last.is_none() || t.rot != was.rot;
        send(client, t, &was, went, turned).await;
        if went {
            (sent, quiet) = (t.pos, 0);
        }
        last = Some(*t);
    }
    got
}

async fn send(client: &mut TestClient, t: &Tick, was: &Tick, moved: bool, turned: bool) {
    let flags = MoveFlags {
        on_ground: t.ground,
        horizontal_collision: t.wall,
    };
    let ([x, y, z], [y_rot, x_rot]) = (t.pos, t.rot);
    match (moved, turned) {
        (true, true) => {
            let all = MovePlayerPosRot {
                x,
                y,
                z,
                y_rot,
                x_rot,
                flags,
            };
            client.send_packet(&all).await
        }
        (true, false) => client.send_packet(&MovePlayerPos { x, y, z, flags }).await,
        (false, true) => {
            let turn = MovePlayerRot {
                y_rot,
                x_rot,
                flags,
            };
            client.send_packet(&turn).await
        }
        (false, false) if (t.ground, t.wall) != (was.ground, was.wall) => {
            client.send_packet(&MovePlayerStatusOnly { flags }).await
        }
        (false, false) => Ok(()),
    }
    .unwrap();
}

/// How many recorded walks run at once: each has an instance of its own, and
/// a machine that falls behind gets their moves late.
pub fn turns() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(4))
}
