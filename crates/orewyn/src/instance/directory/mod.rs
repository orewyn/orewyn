//! The directory of an instance in online mode: the players in the user
//! cache, and else Mojang's profile service
//! ([ADR i0426](../../../docs/adr/i0426-offline-players-by-name.md)).

mod cache;

use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::runtime::Handle;

use crate::config::{Config, Mode};
use crate::model::{Directory, Lookup, ManagedPlayer};
use crate::net::auth::session::SessionService;
use cache::UserCache;

#[derive(Debug)]
struct Online {
    runtime: Handle,
    service: Arc<SessionService>,
    cache: Arc<Cache>,
}

/// The cache and the file behind it.
#[derive(Debug)]
struct Cache {
    players: Mutex<UserCache>,
    /// One write at a time, so that the last state wins.
    writing: Mutex<()>,
}

/// The directory of a running instance; none in offline mode, where the name
/// gives the ID. Call it on the runtime.
///
/// # Errors
///
/// The HTTP client cannot be built.
pub(crate) fn of(config: &Config) -> anyhow::Result<Option<Arc<dyn Directory>>> {
    if config.mode != Mode::Online {
        return Ok(None);
    }
    let service = SessionService::new(&config.services_discovery_url, config.session_timeout)?;
    let cache = Cache {
        players: Mutex::new(UserCache::read(&config.user_cache_file)),
        writing: Mutex::new(()),
    };
    Ok(Some(Arc::new(Online {
        runtime: Handle::current(),
        service: Arc::new(service),
        cache: Arc::new(cache),
    })))
}

impl Cache {
    fn players(&self) -> std::sync::MutexGuard<'_, UserCache> {
        self.players.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds a player and writes the file beside the caller.
    fn add(self: &Arc<Self>, player: ManagedPlayer, runtime: &Handle) {
        self.players().add(player);
        let cache = Arc::clone(self);
        runtime.spawn_blocking(move || cache.write());
    }

    fn write(&self) {
        let _one = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let snapshot = self.players().clone();
        if let Err(e) = snapshot.write() {
            tracing::warn!("the user cache was not saved: {e}");
        }
    }
}

/// An instance that stops does not wait for the writes beside it, so the last
/// state is written once more.
impl Drop for Online {
    fn drop(&mut self) {
        let changed = self.cache.players().changed;
        if changed {
            self.cache.write();
        }
    }
}

impl Directory for Online {
    fn find(&self, name: &str) -> Option<Receiver<Lookup>> {
        let (tx, answer) = sync_channel(1);
        let cached = self.cache.players().get(name);
        if let Some(player) = cached {
            // The receiver is right here.
            let _ = tx.send(Lookup::Found(player));
            return Some(answer);
        }
        let (service, cache) = (Arc::clone(&self.service), Arc::clone(&self.cache));
        let (runtime, name) = (self.runtime.clone(), name.to_owned());
        self.runtime.spawn(async move {
            let found = match service.by_name(&name).await {
                Ok(Some((id, name))) => {
                    let player = ManagedPlayer { id, name };
                    cache.add(player.clone(), &runtime);
                    Lookup::Found(player)
                }
                Ok(None) => Lookup::Unknown,
                Err(e) => {
                    tracing::warn!("{name} was not looked up: {e}");
                    Lookup::Unavailable
                }
            };
            // The instance may have stopped.
            let _ = tx.send(found);
        });
        Some(answer)
    }

    fn seen(&self, player: ManagedPlayer) {
        self.cache.add(player, &self.runtime);
    }
}

/// The directory of a replay: it asks nobody, because the recording holds the
/// answers.
#[derive(Debug)]
struct Replayed;

impl Directory for Replayed {
    fn find(&self, _: &str) -> Option<Receiver<Lookup>> {
        None
    }

    fn seen(&self, _: ManagedPlayer) {}
}

/// The directory of a replay of an instance with this config.
pub(crate) fn replayed(config: &Config) -> Option<Arc<dyn Directory>> {
    let replayed: Arc<dyn Directory> = Arc::new(Replayed);
    (config.mode == Mode::Online).then_some(replayed)
}
