//! Sending the outbox and the claims over one link.

use std::collections::VecDeque;

use anyhow::ensure;

use super::Outbox;
use super::claim::{Claims, Request};
use crate::instance::cluster::calls::Calls;
use crate::instance::cluster::protocol::{CLAIMS, decode, encode};
use crate::instance::cluster::service::messages::{FromService, ToService};
use crate::net::link::{LinkReceiver, LinkSender};

/// The most writes on the way at once, so that neither side's queue fills
/// while the other does not read.
const WINDOW: usize = 64;

/// Sends the waiting writes in their order, from the oldest, and forgets each
/// one that is answered; sends claims as they are asked, and the cluster calls
/// of the plugins. Returns when the service instance closes the link.
///
/// What is on the way when a link ends is sent again on the next one.
/// `progressed` is set once a write is answered.
pub(in crate::instance::cluster) async fn send(
    outbox: &Outbox,
    sender: &LinkSender,
    receiver: &mut LinkReceiver,
    progressed: &mut bool,
    calls: &mut Calls,
) -> anyhow::Result<()> {
    let mut requests = outbox.0.requests.lock().await;
    let ended = exchange(outbox, sender, receiver, &mut requests, progressed, calls).await;
    // Whoever still waits hears now that the link is gone.
    while requests.try_recv().is_ok() {}
    ended
}

async fn exchange(
    outbox: &Outbox,
    sender: &LinkSender,
    receiver: &mut LinkReceiver,
    requests: &mut tokio::sync::mpsc::Receiver<Request>,
    progressed: &mut bool,
    calls: &mut Calls,
) -> anyhow::Result<()> {
    let mut sent = VecDeque::new();
    let mut claims = Claims::default();
    let mut last = 0;
    // Whether the outbox may hold a write that is not sent, and whether the
    // link still takes one.
    let (mut more, mut open) = (true, true);
    loop {
        if open {
            open = claims.send(sender, last, !more).await?;
        }
        tokio::select! {
            // Answers first: on a link that is about to fail, each one that is
            // taken is a write that is not sent again.
            biased;
            message = receiver.recv() => {
                let Some(message) = message? else {
                    return Ok(());
                };
                match decode(&message)? {
                    FromService::Written { seq, written } => {
                        ensure!(sent.pop_front() == Some(seq), "an answer out of order");
                        outbox.answered(seq, written).await?;
                        *progressed = true;
                    }
                    FromService::Claimed { id, claim } => claims.answered(outbox, id, claim).await?,
                    FromService::Answered { id, answer } => calls.answered(id, answer).await,
                }
            }
            Some(request) = requests.recv() => {
                claims.queue(request);
                // Its writes may not be announced yet: look again.
                more = true;
            }
            call = calls.recv(), if open => open = calls.forward(call, sender).await?,
            // Only when idle: else each write of a busy caller would restart
            // the read below, and nothing would be sent.
            () = outbox.0.added.notified(), if !more => more = true,
            entry = outbox.0.store.next(last), if open && more && claims.idle() && sent.len() < WINDOW => {
                let Some(entry) = entry? else {
                    more = false;
                    continue;
                };
                last = entry.seq;
                // A service that has no claims, such as one that was rolled
                // back, holds nothing to release and cannot read a release.
                if entry.value.is_empty() && sender.version() < CLAIMS {
                    outbox.answered(entry.seq, false).await?;
                    continue;
                }
                sent.push_back(entry.seq);
                let write = ToService::Write {
                    stream: outbox.0.stream.clone(),
                    seq: entry.seq,
                    oldest: sent.front().copied().unwrap_or(entry.seq),
                    key: entry.key,
                    epoch: entry.epoch,
                    value: entry.value,
                };
                // A failed send ends nothing yet: the answers that have
                // arrived are still to be taken, and then the failure.
                open = sender.send(encode(&write)?).await.is_ok();
            }
        }
    }
}
