//! One link of a game instance, as the service instance serves it.

use anyhow::Context as _;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::mpsc;

use super::messages::{FromService, ToService};
use super::{Claim, Held, ServiceStorage, To, WriteId};
use crate::instance::cluster::protocol::{
    CHATTING, CLAIMS, SHARING, TAKEOVER, WHISPERS, WRITES, decode, encode,
};
use crate::model::access::SHARED;
use crate::net::link::{Link, LinkReceiver, LinkSender, Version};

/// The answers that wait to be sent: more than a game instance asks for
/// before it reads them.
const ANSWERS: usize = 128;

/// What the reader asks the sender for.
enum Queued {
    Answer(FromService),
    /// Every shared entry, and from then on each one that is written.
    Shared,
}

/// What the other links tell this one: the players wanted elsewhere, and the
/// chat lines and private messages.
type Heard = (
    broadcast::Receiver<(String, String)>,
    Option<broadcast::Receiver<(To, FromService)>>,
);

/// Answers a game instance, and tells it the shared entries when it asks: all
/// of them, then each one that is written. Reading goes on while sending waits,
/// so that two sides that both send cannot stop each other.
pub(super) async fn serve(link: Link, game: &str, held: &Held) -> anyhow::Result<()> {
    let version = link.version();
    // Heard from the start of the link, so that no later line is missed.
    let chat = (version >= CHATTING).then(|| held.chat.subscribe());
    let (sender, receiver) = link.split();
    let (answers, queued) = mpsc::channel(ANSWERS);
    // Heard from the start, so that a claim of another link is not missed.
    let wanted = held.wanted.subscribe();
    let to = (game, version);
    tokio::select! {
        ended = answer(receiver, version, game, held, answers) => ended,
        ended = deliver(sender, held, queued, to, (wanted, chat)) => ended,
    }
}

/// Takes one message at a time and in their order: a claim sees the writes
/// that were sent before it. A message that the storage fails on ends the
/// link, so that a write is sent again.
async fn answer(
    mut receiver: LinkReceiver,
    version: Version,
    game: &str,
    held: &Held,
    answers: mpsc::Sender<Queued>,
) -> anyhow::Result<()> {
    while let Some(message) = receiver.recv().await? {
        anyhow::ensure!(version >= WRITES, "unknown message");
        let answer = match decode(&message)? {
            ToService::Write {
                stream,
                seq,
                oldest,
                key,
                epoch,
                value,
            } => {
                // Under the name of the certificate, so that the copy of an
                // outbox file on another instance is a writer of its own.
                let writer = format!("{game}/{stream}");
                let id = WriteId {
                    writer: &writer,
                    seq,
                    oldest,
                };
                let written = if value.is_empty() {
                    held.storage.release(id, &key, epoch).await?
                } else {
                    held.storage.put(id, &key, epoch, &value).await?
                };
                if written && key.starts_with(SHARED) {
                    // No link listens: the next one reads the storage.
                    let _ = held.changed.send(key);
                }
                Queued::Answer(FromService::Written { seq, written })
            }
            ToService::Claim { id, key, join } => {
                anyhow::ensure!(version >= CLAIMS, "unknown message");
                let gone = |holder: &str| held.gone(holder);
                let claim = held.storage.claim(&key, game, &gone).await?;
                if join && let Claim::Held { by } = &claim {
                    // A holder that is not linked is taken over in time instead.
                    let _ = held.wanted.send((by.clone(), key));
                }
                Queued::Answer(FromService::Claimed { id, claim })
            }
            ToService::SendShared => {
                anyhow::ensure!(version >= SHARING, "unknown message");
                Queued::Shared
            }
            ToService::Chat { line } => {
                anyhow::ensure!(version >= CHATTING, "unknown message");
                // No other link listens: nobody is there to read it.
                let others = To::AllBut(game.to_owned());
                let _ = held.chat.send((others, FromService::Chat { line }));
                continue;
            }
            ToService::Whisper(whisper) => {
                anyhow::ensure!(version >= WHISPERS, "unknown message");
                Queued::Answer(held.whisper(game, whisper))
            }
            ToService::Online { names } => {
                anyhow::ensure!(version >= WHISPERS, "unknown message");
                held.online().insert(game.to_owned(), names);
                continue;
            }
        };
        answers.send(answer).await.context("the link is gone")?;
    }
    Ok(())
}

/// Sends the value that a key has now, so that writes of two links that are
/// told out of order still leave the newest.
async fn share(
    sender: &LinkSender,
    storage: &dyn ServiceStorage,
    key: String,
) -> anyhow::Result<()> {
    if let Some(value) = storage.get(&key).await? {
        sender
            .send(encode(&FromService::Shared { key, value })?)
            .await?;
    }
    Ok(())
}

async fn deliver(
    sender: LinkSender,
    held: &Held,
    mut queued: mpsc::Receiver<Queued>,
    (game, version): (&str, Version),
    (mut wanted, mut chat): Heard,
) -> anyhow::Result<()> {
    let storage = held.storage.as_ref();
    let mut changes: Option<broadcast::Receiver<String>> = None;
    loop {
        tokio::select! {
            // Before the answers, so that a holder reads it before the answer
            // to any claim that it makes after it has given the player up.
            biased;
            asked = wanted.recv() => match asked {
                Ok((by, key)) if by == game && version >= TAKEOVER => {
                    sender.send(encode(&FromService::Wanted { key })?).await?;
                }
                // Another's, or too many at once: the claimant asks again.
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return Ok(()),
            },
            next = queued.recv() => match next {
                None => return Ok(()),
                Some(Queued::Answer(answer)) => sender.send(encode(&answer)?).await?,
                Some(Queued::Shared) => {
                    // Heard from before the entries are read, so that no write is missed.
                    changes = Some(held.changed.subscribe());
                    for key in storage.keys(SHARED).await? {
                        share(&sender, storage, key).await?;
                    }
                    sender.send(encode(&FromService::AllShared)?).await?;
                }
            },
            // A link that fell behind ends, and the next one gets every entry.
            key = next(&mut changes) => share(&sender, storage, key?).await?,
            said = next(&mut chat) => match said {
                Ok((to, message)) if to.includes(game) => {
                    sender.send(encode(&message)?).await?;
                }
                Ok(_) => {}
                Err(RecvError::Lagged(lines)) => tracing::warn!(game, lines, "chat lines or private messages are lost"),
                Err(e @ RecvError::Closed) => return Err(e.into()),
            },
        }
    }
}

/// The next value of a channel; never one of a channel that is not listened to.
async fn next<T: Clone>(from: &mut Option<broadcast::Receiver<T>>) -> Result<T, RecvError> {
    match from {
        Some(from) => from.recv().await,
        None => std::future::pending().await,
    }
}
