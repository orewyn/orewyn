//! The players an instance can name: those in the user cache, and else
//! Mojang's profile service. Commands ask in online mode
//! ([ADR-0329](../../../docs/adr/ADR-0329-offline-players-by-name.md)); plugins
//! ask in both modes ([ADR-0375](../../../docs/adr/ADR-0375-plugins-look-up-profiles.md)).

mod cache;
mod profiles;

use crate::clock::Clock;
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use tokio::runtime::Handle;

use crate::config::{Config, Mode};
use crate::model::{Directory, Lookup, ManagedPlayer};
use crate::net::auth::session::SessionService;
use cache::UserCache;

#[derive(Debug)]
pub(crate) struct Names {
    /// Whether the user cache is the instance's file: in online mode only,
    /// so that Mojang's IDs never reach an offline instance's file.
    online: bool,
    profiles: profiles::Kept,
    /// For the lookups that outlive the call.
    this: Weak<Names>,
    runtime: Handle,
    service: Arc<SessionService>,
    cache: Arc<Cache>,
    clock: Arc<dyn Clock>,
}

/// The cache and the file behind it.
#[derive(Debug)]
struct Cache {
    players: Mutex<UserCache>,
    /// One write at a time, so that the last state wins.
    writing: Mutex<()>,
}

/// The names of a running instance. Call it on the runtime.
///
/// # Errors
///
/// The HTTP client cannot be built.
pub(crate) fn of(config: &Config, clock: Arc<dyn Clock>) -> anyhow::Result<Arc<Names>> {
    let online = config.mode == Mode::Online;
    let (url, timeout) = (&config.services_discovery_url, config.session_timeout);
    let service = SessionService::new(url, timeout, Arc::clone(&clock))?;
    let players = if online {
        UserCache::read(&config.user_cache_file)
    } else {
        UserCache::read(std::path::Path::new(""))
    };
    let cache = Cache {
        players: Mutex::new(players),
        writing: Mutex::new(()),
    };
    Ok(Arc::new_cyclic(|this| Names {
        this: Weak::clone(this),
        online,
        profiles: profiles::Kept::default(),
        runtime: Handle::current(),
        service: Arc::new(service),
        cache: Arc::new(cache),
        clock,
    }))
}

impl Names {
    /// What commands ask; none in offline mode, where the name gives the ID.
    pub(crate) fn for_commands(self: &Arc<Self>) -> Option<Arc<dyn Directory>> {
        let names: Arc<dyn Directory> = Arc::<Self>::clone(self);
        self.online.then_some(names)
    }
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
            tracing::warn!(exception.message = %e, "the user cache was not saved");
        }
    }
}

/// An instance that stops does not wait for the writes beside it, so the last
/// state is written once more.
impl Drop for Names {
    fn drop(&mut self) {
        let changed = self.online && self.cache.players().changed;
        if changed {
            self.cache.write();
        }
    }
}

impl Directory for Names {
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
                    tracing::warn!(
                        user.name = %name,
                        exception.message = %e,
                        "a name was not looked up"
                    );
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
