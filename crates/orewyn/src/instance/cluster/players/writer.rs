//! What goes to the outbox for the held players, one at a time and in order.

use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;
use uuid::Uuid;

use super::key;
use crate::instance::cluster::{Delivery, Outbox};

/// How long a stop waits for the service to have the last writes.
const FLUSH: Duration = Duration::from_secs(5);

pub(super) enum Write {
    /// The player may be held from now on.
    Note {
        uuid: Uuid,
        noted: oneshot::Sender<()>,
    },
    /// The player is not held.
    Forget {
        uuid: Uuid,
    },
    Save {
        uuid: Uuid,
        epoch: u64,
        data: Vec<u8>,
    },
    Release {
        uuid: Uuid,
        epoch: u64,
    },
    /// Answers with the writes that the service has not answered, once all
    /// before it are kept.
    Flush(oneshot::Sender<JoinSet<()>>),
}

/// Warns when the service refused a write: another instance has the player.
async fn watch(uuid: Uuid, delivery: Delivery) {
    if matches!(delivery.written().await, Ok(false)) {
        tracing::warn!(%uuid, "a player's data was not saved: another instance holds it");
    }
}

pub(super) async fn run(outbox: Outbox, mut writes: mpsc::Receiver<Write>) {
    let mut waiting = JoinSet::new();
    while let Some(write) = writes.recv().await {
        while waiting.try_join_next().is_some() {}
        let kept = match write {
            Write::Note { uuid, noted } => outbox.note_hold(&key(uuid)).await.map(|()| {
                let _ = noted.send(());
            }),
            Write::Forget { uuid } => outbox.drop_hold(&key(uuid)).await,
            Write::Save { uuid, epoch, data } => {
                let put = outbox.put(&key(uuid), epoch, &data).await;
                put.map(|delivery| drop(waiting.spawn(watch(uuid, delivery))))
            }
            Write::Release { uuid, epoch } => release(&outbox, uuid, epoch)
                .await
                .map(|delivery| drop(waiting.spawn(watch(uuid, delivery)))),
            Write::Flush(done) => {
                let _ = done.send(std::mem::take(&mut waiting));
                Ok(())
            }
        };
        if let Err(e) = kept {
            tracing::error!("cannot keep a write of a player: {e:#}");
        }
    }
}

async fn release(outbox: &Outbox, uuid: Uuid, epoch: u64) -> anyhow::Result<Delivery> {
    let delivery = outbox.release(&key(uuid), epoch).await?;
    outbox.drop_hold(&key(uuid)).await?;
    Ok(delivery)
}

/// Waits until the writes so far are in the outbox, and with `answered` until
/// the service has them.
pub(super) async fn flush(writes: &mpsc::Sender<Write>, answered: bool) {
    let (done, kept) = oneshot::channel();
    if writes.send(Write::Flush(done)).await.is_err() {
        return;
    }
    if let Ok(waiting) = kept.await
        && answered
    {
        let _ = tokio::time::timeout(FLUSH, waiting.join_all()).await;
    }
}
