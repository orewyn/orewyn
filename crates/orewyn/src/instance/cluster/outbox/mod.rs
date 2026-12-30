//! The outbox of a game instance: every write to the service instance goes
//! through it. A write is on disk before [`Outbox::put`] returns, waits while
//! the service instance is away, and is made there once and in order
//! ([ADR-0300](../../../../docs/adr/ADR-0300-outbox.md)).

mod claim;
mod send;
mod store;

use crate::clock;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context as _, ensure};
use tokio::sync::{Mutex, Notify, mpsc, oneshot};
use tokio_util::sync::{CancellationToken, DropGuard};

use claim::Request;
pub(in crate::instance::cluster) use send::send;
use store::Store;

/// The longest key.
const MAX_KEY: usize = 512;

/// The longest value. A byte can take two in a message, which the link limits
/// to 8 MiB.
// ponytail: encode the value as bytes, not as a list, when one is larger.
const MAX_VALUE: usize = 3 * 1024 * 1024;

/// The most bytes that wait, of keys, values and rows. A full outbox refuses writes.
// ponytail: a constant; a config key when a cluster outlasts it.
const MAX_WAITING: usize = 256 * 1024 * 1024;

/// The writes of a game instance that the service instance has not answered.
/// Clones share one outbox.
#[derive(Clone)]
pub struct Outbox(Arc<Shared>);

struct Shared {
    store: Store,
    /// Names the numbers of this file to the service instance.
    stream: String,
    state: Mutex<State>,
    added: Notify,
    /// The claims on their way to the sender.
    claims: mpsc::Sender<Request>,
    /// Held by the sender of the current link.
    requests: Mutex<mpsc::Receiver<Request>>,
    /// Whether a link takes claims now.
    linked: AtomicBool,
    /// Set when the sender has stopped: no answer comes any more.
    stopped: CancellationToken,
}

struct State {
    /// What the waiting writes take, as [`store::size`] counts it.
    bytes: usize,
    /// The number of the last write that is kept.
    last: u64,
    /// Who waits for the answer of a write, by its number.
    waiting: BTreeMap<u64, oneshot::Sender<bool>>,
}

impl Shared {
    async fn keep(&self, key: &str, epoch: u64, value: &[u8]) -> anyhow::Result<Delivery> {
        let size = store::size(key, value);
        // Held over the insert, so that no answer comes before its waiter.
        let mut state = self.state.lock().await;
        ensure!(
            state.bytes.saturating_add(size) <= MAX_WAITING,
            "the outbox is full: the service instance is away too long"
        );
        let seq = self.store.push(key, epoch, value).await?;
        state.bytes = state.bytes.saturating_add(size);
        state.last = seq;
        let (answer, receiver) = oneshot::channel();
        state.waiting.insert(seq, answer);
        self.added.notify_one();
        Ok(Delivery {
            answer: receiver,
            stopped: self.stopped.clone(),
        })
    }
}

fn check_key(key: &str) -> anyhow::Result<()> {
    ensure!(
        !key.is_empty() && key.len() <= MAX_KEY,
        "a key has 1 to {MAX_KEY} bytes"
    );
    Ok(())
}

/// The answer to one write, which comes when the service instance has it.
pub struct Delivery {
    answer: oneshot::Receiver<bool>,
    stopped: CancellationToken,
}

impl Delivery {
    /// Waits for the answer: whether the value was written, or refused because
    /// its epoch is not the stored one.
    ///
    /// # Errors
    ///
    /// The instance stopped first. The write stays in the outbox and is sent
    /// after the next start.
    pub async fn written(self) -> anyhow::Result<bool> {
        let answer = tokio::select! {
            // An answer that has come counts, also after the stop.
            biased;
            answer = self.answer => answer.ok(),
            () = self.stopped.cancelled() => None,
        };
        answer.context("the instance stopped before the answer")
    }
}

impl Outbox {
    pub(in crate::instance::cluster) async fn open(path: &Path) -> anyhow::Result<Self> {
        let (store, stream) = Store::open(path).await?;
        let state = State {
            bytes: store.bytes().await?,
            last: store.last().await?,
            waiting: BTreeMap::new(),
        };
        let (claims, requests) = mpsc::channel(claim::WAITING);
        Ok(Self(Arc::new(Shared {
            store,
            stream,
            state: Mutex::new(state),
            added: Notify::new(),
            claims,
            requests: Mutex::new(requests),
            linked: AtomicBool::new(false),
            stopped: CancellationToken::new(),
        })))
    }

    /// Says whether a link that takes claims is up.
    pub(in crate::instance::cluster) fn set_linked(&self, linked: bool) {
        self.0.linked.store(linked, Ordering::Release);
    }

    /// Whether a link that takes claims is up.
    pub(in crate::instance::cluster) fn linked(&self) -> bool {
        self.0.linked.load(Ordering::Acquire)
    }

    /// Waits until the service instance has answered every write.
    pub(in crate::instance::cluster) async fn drained(&self) {
        while self.0.state.lock().await.bytes > 0 {
            clock::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Notes that this instance may hold `key`, until [`Self::drop_hold`].
    pub(in crate::instance::cluster) async fn note_hold(&self, key: &str) -> anyhow::Result<()> {
        self.0.store.note_hold(key).await
    }

    pub(in crate::instance::cluster) async fn drop_hold(&self, key: &str) -> anyhow::Result<()> {
        self.0.store.drop_hold(key).await
    }

    /// The keys that were noted and not dropped, such as before a crash.
    pub(in crate::instance::cluster) async fn noted_holds(&self) -> anyhow::Result<Vec<String>> {
        self.0.store.holds().await
    }

    /// Ends every wait for an answer when the guard is dropped: the sender holds it.
    pub(in crate::instance::cluster) fn sending(&self) -> DropGuard {
        self.0.stopped.clone().drop_guard()
    }

    /// Writes a value to the service instance, as
    /// [`ServiceStorage::put`](super::ServiceStorage::put) does, now or when
    /// it is back. The write is kept once this returns.
    ///
    /// # Errors
    ///
    /// The key or the value is empty or too long, the outbox is full, or its
    /// file cannot be written. Nothing is kept then.
    pub async fn put(&self, key: &str, epoch: u64, value: &[u8]) -> anyhow::Result<Delivery> {
        check_key(key)?;
        ensure!(
            !value.is_empty() && value.len() <= MAX_VALUE,
            "a value has 1 to {MAX_VALUE} bytes"
        );
        self.queue(key, epoch, value).await
    }

    /// Ends the hold that [`Self::claim`] gave on a key, as
    /// [`ServiceStorage::release`](super::ServiceStorage::release) does, after
    /// the writes before it. It is kept as a write is.
    ///
    /// # Errors
    ///
    /// As for [`Self::put`].
    pub async fn release(&self, key: &str, epoch: u64) -> anyhow::Result<Delivery> {
        check_key(key)?;
        self.queue(key, epoch, &[]).await
    }

    /// Keeps a write; an empty value is a release.
    async fn queue(&self, key: &str, epoch: u64, value: &[u8]) -> anyhow::Result<Delivery> {
        // A task of its own: a caller that gives up midway must not leave a
        // write on disk that is neither counted nor announced to the sender.
        let shared = Arc::clone(&self.0);
        let (key, value) = (key.to_owned(), value.to_vec());
        tokio::spawn(async move { shared.keep(&key, epoch, &value).await }).await?
    }

    /// Forgets an answered write and tells who waits for it.
    async fn answered(&self, seq: u64, written: bool) -> anyhow::Result<()> {
        let mut state = self.0.state.lock().await;
        let bytes = self.0.store.remove(seq).await?;
        state.bytes = state.bytes.saturating_sub(bytes);
        if let Some(answer) = state.waiting.remove(&seq) {
            // Nobody waits any more: fine.
            let _ = answer.send(written);
        }
        Ok(())
    }
}
