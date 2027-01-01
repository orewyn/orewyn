//! What the edges of one proxy have in common, so that a player stays one
//! player while their connection moves between game instances
//! ([ADR-0294](../../../docs/adr/ADR-0294-switching-instances.md)). A standalone
//! instance has one edge, which has this to itself.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::edge::context::EdgeContext;
use crate::edge::directory::Directory;
use crate::edge::sessions::Sessions;
use crate::edge::states::external::Target;
use crate::edge::throttle::LoginThrottle;
use crate::model::EdgeLink;
use crate::model::window::Quiet;

/// The players of an instance and, on a proxy, where they can go.
#[derive(Debug)]
pub struct Shared {
    /// The connection of each player in play.
    pub(crate) sessions: Sessions,
    /// The login budget of each address.
    pub(crate) logins: LoginThrottle,
    /// The line about a login that did not come through the proxy.
    pub(crate) unforwarded: Quiet,
    /// Players in the play state.
    online: AtomicU32,
    /// The next entity ID to give a player.
    next_entity_id: AtomicI32,
    /// The edge of each linked game instance, by its name.
    games: Mutex<BTreeMap<String, Arc<EdgeContext>>>,
    /// On a proxy, the linked game instances that are stopping.
    draining: Mutex<BTreeSet<String>>,
    /// On a proxy, who is listed on which game instance.
    pub directory: Directory,
    /// On a proxy, the channel to the kernel of its own plugins.
    proxy: OnceLock<EdgeLink>,
    /// On a proxy, its external instances, by name.
    external: OnceLock<BTreeMap<String, Target>>,
    /// On a proxy, where a player of a lost game instance goes, in order.
    fallback: OnceLock<Vec<String>>,
    /// On a proxy, the commands of its own that the admin turned off.
    commands_off: OnceLock<BTreeSet<String>>,
    /// On a proxy, the operator levels that the config gives its commands, by name.
    command_levels: OnceLock<BTreeMap<String, u8>>,
    /// On a proxy, the commit that it is built from.
    commit: OnceLock<&'static str>,
    /// On a proxy, the host and port that its players are sent to when it stops.
    successor: OnceLock<(String, u16)>,
}

impl Shared {
    /// Nothing shared yet, with the login budget of each address.
    #[must_use]
    pub fn new(logins_per_minute: u32) -> Self {
        Self {
            sessions: Sessions::default(),
            logins: LoginThrottle::new(logins_per_minute),
            unforwarded: Quiet::default(),
            online: AtomicU32::new(0),
            next_entity_id: AtomicI32::new(1),
            games: Mutex::default(),
            draining: Mutex::default(),
            directory: Directory::default(),
            proxy: OnceLock::new(),
            external: OnceLock::new(),
            fallback: OnceLock::new(),
            commands_off: OnceLock::new(),
            command_levels: OnceLock::new(),
            commit: OnceLock::new(),
            successor: OnceLock::new(),
        }
    }

    /// Sets the kernel that checks each new player of a proxy before a game
    /// instance does. It is set once, before the first connection.
    pub fn set_proxy(&self, link: EdgeLink) {
        // A second call would be a bug of the caller; the first link stays.
        let _ = self.proxy.set(link);
    }

    pub(crate) fn proxy(&self) -> Option<&EdgeLink> {
        self.proxy.get()
    }

    /// Sets the external instances of a proxy, once, before the first connection.
    pub fn set_external(&self, external: BTreeMap<String, Target>) {
        let _ = self.external.set(external);
    }

    /// Turns off the proxy's own commands of these names.
    pub fn set_commands_off(&self, names: &[String]) {
        let _ = self.commands_off.set(names.iter().cloned().collect());
    }

    /// Sets the operator levels of the proxy's own commands, once, before the first
    /// connection.
    pub fn set_command_levels(&self, levels: BTreeMap<String, u8>) {
        let _ = self.command_levels.set(levels);
    }

    /// The operator level that the proxy's own command `name` needs: the config's,
    /// or else `default`.
    pub(crate) fn command_level(&self, name: &str, default: u8) -> u8 {
        let set = self.command_levels.get().and_then(|l| l.get(name));
        set.copied().unwrap_or(default)
    }

    /// Sets the commit that a proxy is built from, once, before the first connection.
    pub fn set_commit(&self, commit: &'static str) {
        let _ = self.commit.set(commit);
    }

    pub(crate) fn commit(&self) -> &'static str {
        self.commit.get().copied().unwrap_or("unknown")
    }

    /// Whether the proxy's own command `name` is on.
    pub(crate) fn has_command(&self, name: &str) -> bool {
        !self
            .commands_off
            .get()
            .is_some_and(|off| off.contains(name))
    }

    /// The external instance `name`.
    pub(crate) fn external(&self, name: &str) -> Option<&Target> {
        self.external.get()?.get(name)
    }

    /// Sets `cluster.fallback` of a proxy, once, before the first connection.
    pub fn set_fallback(&self, order: Vec<String>) {
        let _ = self.fallback.set(order);
    }

    /// Sets `cluster.transfer-to` of a proxy, once, before the first connection.
    pub fn set_successor(&self, address: (String, u16)) {
        let _ = self.successor.set(address);
    }

    /// The names of the instances of a proxy, game and external ones.
    pub(crate) fn instance_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.games().keys().cloned().collect();
        let external = self.external.get().into_iter().flat_map(BTreeMap::keys);
        names.extend(external.cloned());
        names
    }

    /// Where the players go when the proxy stops, if it says so.
    pub(crate) fn successor(&self) -> Option<&(String, u16)> {
        self.successor.get()
    }

    /// The instances for a player of a lost game instance, in the order to try
    /// them: `cluster.fallback`, or else every linked game instance by name.
    pub(crate) fn fallbacks(&self) -> Vec<String> {
        match self.fallback.get() {
            Some(order) if !order.is_empty() => order.clone(),
            _ => self.games().keys().cloned().collect(),
        }
    }

    fn games(&self) -> MutexGuard<'_, BTreeMap<String, Arc<EdgeContext>>> {
        self.games.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds the edge of a game instance, or with `None` takes it away.
    pub fn set_game(&self, name: &str, edge: Option<Arc<EdgeContext>>) {
        let mut games = self.games();
        match edge {
            Some(edge) => games.insert(name.to_owned(), edge),
            None => games.remove(name),
        };
    }

    /// Records whether the game instance `name` is stopping.
    pub fn set_draining(&self, name: &str, draining: bool) {
        let mut names = self.draining.lock().unwrap_or_else(PoisonError::into_inner);
        if draining {
            names.insert(name.to_owned());
        } else {
            names.remove(name);
        }
    }

    /// Whether the game instance `name` said that it stops.
    pub fn draining(&self, name: &str) -> bool {
        let names = self.draining.lock().unwrap_or_else(PoisonError::into_inner);
        names.contains(name)
    }

    /// The edge of a linked game instance.
    pub fn game(&self, name: &str) -> Option<Arc<EdgeContext>> {
        self.games().get(name).cloned()
    }

    /// Whether `edge` is still that of a linked game instance.
    pub(crate) fn is_linked(&self, edge: &Arc<EdgeContext>) -> bool {
        self.games().values().any(|game| Arc::ptr_eq(game, edge))
    }

    /// The edges of all linked game instances.
    pub(crate) fn all_games(&self) -> Vec<Arc<EdgeContext>> {
        self.games().values().cloned().collect()
    }

    /// Where a new player goes: the first linked game instance by name.
    pub fn first_game(&self) -> Option<Arc<EdgeContext>> {
        self.games().values().next().cloned()
    }

    /// Players in the play state now.
    pub fn online(&self) -> u32 {
        self.online.load(Ordering::Relaxed)
    }

    /// Counts a player in play until the guard is dropped.
    pub(crate) fn join(&self) -> OnlineGuard<'_> {
        self.online.fetch_add(1, Ordering::Relaxed);
        OnlineGuard(&self.online)
    }

    /// A fresh entity ID.
    pub fn entity_id(&self) -> i32 {
        self.next_entity_id.fetch_add(1, Ordering::Relaxed)
    }
}

/// Holds one place in the online count.
pub(crate) struct OnlineGuard<'a>(&'a AtomicU32);

impl Drop for OnlineGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}
