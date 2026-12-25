//! Carries the packets of a player on an external instance both ways. The
//! proxy does not read them: each side compresses with its own threshold.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::Relayed;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::rate::PacketBudget;
use crate::net::Connection;
use crate::protocol::Uuid;

/// Serves the player until a side closes, the player logs in again or the
/// proxy shuts down.
pub(crate) async fn relay(relayed: Relayed, ctx: &Arc<EdgeContext>) -> Result<(), EdgeError> {
    let Relayed {
        mut client,
        mut instance,
        player,
        _place,
    } = relayed;
    let (session, ()) = ctx.shared.sessions.begin(player, Uuid::nil(), || ());
    let replaced = session.replaced();
    let _online = ctx.shared.join();
    let budget = PacketBudget::new(ctx.settings.max_packets_per_second, Instant::now());
    let result = tokio::select! {
        r = carry(&mut client, &mut instance, budget) => r,
        () = replaced.cancelled() => Ok(()),
        () = ctx.shutdown.cancelled() => Err(EdgeError::Shutdown),
    };
    session.end(|| ());
    // What the instance said last, such as why it ends, still reaches the client.
    tokio::join!(client.shutdown_and_drain(), instance.shutdown());
    result
}

/// The bytes queued to a side that are written before more are read. A small
/// frame can unpack to megabytes, so a batch is bounded in bytes.
const BATCH: usize = 64 * 1024;

/// How long an instance that no longer takes packets has to say why.
const LAST_WORDS: Duration = Duration::from_secs(1);

/// Moves packets until a side fails. A write that waits holds back the reads,
/// so a slow side slows the other down and nothing piles up.
async fn carry(
    client: &mut Connection,
    instance: &mut Connection,
    mut budget: PacketBudget,
) -> Result<(), EdgeError> {
    loop {
        tokio::select! {
            frame = client.read_frame() => {
                let sent = forward(frame?, client, instance, Some(&mut budget)).await;
                if let Err(e) = sent {
                    // An instance that kicks a player or stops closes while
                    // the client still sends: its reason is still to be read.
                    if matches!(e, EdgeError::Net(_)) {
                        let _ = tokio::time::timeout(LAST_WORDS, drain(instance, client)).await;
                    }
                    return Err(e);
                }
            }
            frame = instance.read_frame() => {
                forward(frame?, instance, client, None).await?;
            }
        }
    }
}

/// Carries what `from` still sends until it closes.
async fn drain(from: &mut Connection, to: &mut Connection) -> Result<(), EdgeError> {
    loop {
        let frame = from.read_frame().await?;
        forward(frame, from, to, None).await?;
    }
}

/// Queues `first` and every frame that arrived with it, and writes them.
async fn forward(
    first: Vec<u8>,
    from: &mut Connection,
    to: &mut Connection,
    mut budget: Option<&mut PacketBudget>,
) -> Result<(), EdgeError> {
    let mut frame = Some(first);
    while let Some(payload) = frame {
        if let Some(budget) = budget.as_deref_mut()
            && !budget.take(Instant::now())
        {
            return Err(EdgeError::Flood {
                per_second: budget.per_second(),
            });
        }
        if !to.can_frame(&payload) {
            return Err(EdgeError::Unexpected("a packet too long to carry"));
        }
        to.queue_frame(&payload);
        if to.queued() >= BATCH {
            to.flush().await?;
        }
        frame = from.buffered_frame()?;
    }
    to.flush().await?;
    Ok(())
}
