//! Carries the packets of a player on an external instance both ways. The
//! proxy does not read them: each side compresses with its own threshold.

use std::sync::Arc;
use std::time::Instant;

use super::Relayed;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::rate::PacketBudget;
use crate::net::{Connection, NetError};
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
                let mut frame = Some(frame?);
                while let Some(payload) = frame {
                    if !budget.take(Instant::now()) {
                        return Err(EdgeError::Flood { per_second: budget.per_second() });
                    }
                    instance.queue_frame(&payload);
                    frame = client.buffered_frame()?;
                }
                instance.flush().await?;
            }
            frame = instance.read_frame() => {
                forward_all(frame?, instance, client).await?;
            }
        }
    }
}

/// Queues `first` and every frame that arrived with it, and writes them once.
async fn forward_all(
    first: Vec<u8>,
    from: &mut Connection,
    to: &mut Connection,
) -> Result<(), NetError> {
    let mut frame = Some(first);
    while let Some(payload) = frame {
        to.queue_frame(&payload);
        frame = from.buffered_frame()?;
    }
    to.flush().await
}
