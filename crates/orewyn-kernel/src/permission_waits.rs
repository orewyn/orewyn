//! A player who joins runs no command until each plugin with `host:permissions/write` has set
//! their permissions, and is asked for again until then
//! ([ADR-3531](../../../docs/adr/ADR-3531-a-player-waits-for-the-permission-plugin.md)).

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The event that asks for the permissions of a player.
const WANTED: &str = "orewyn:world/permissions-wanted";
/// The ticks before a player is asked for again: 1 second, then twice as long each time.
const FIRST: u64 = 20;
/// The longest wait between two asks: 1 minute.
const MOST: u64 = 60 * 20;
/// The ticks after which a wait is worth an alert: 5 seconds.
const LATE: u64 = 5 * 20;
/// The ticks without a late player after which the next one raises an alert again.
const CALM: u64 = 60 * 20;

/// When a player was first asked for, and when next.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asking {
    since: u64,
    next: u64,
    wait: u64,
}

impl State {
    /// The plugins that set the permissions of players.
    pub(crate) fn permission_plugins(&self) -> BTreeSet<String> {
        let manifests = self.slots.iter().map(|s| &s.manifest);
        let setting = manifests.filter(|m| m.sets_permissions());
        setting.map(|m| m.id.to_string()).collect()
    }

    /// Takes all rights from a joining player until the permission plugins have set theirs.
    pub(crate) fn wait_for_permissions(&mut self, player: EntityId) {
        let plugins = self.permission_plugins();
        if plugins.is_empty() {
            return;
        }
        self.worlds.set_client(player, |r| {
            Arc::make_mut(&mut r.permissions).wait_for(plugins);
        });
        let asking = Asking {
            since: self.tick,
            next: self.tick + FIRST,
            wait: FIRST,
        };
        self.places.asking.insert(player, asking);
        self.ask_for_permissions(player);
    }

    fn ask_for_permissions(&mut self, player: EntityId) {
        let world = self.members.get(&player).cloned().unwrap_or_default();
        let handle = self.handles.ensure(player);
        self.raise(WANTED, handle, &world, "");
    }

    /// Asks again for each player who still waits, and alerts the admin about a long wait.
    pub(crate) fn ask_permissions_again(&mut self) {
        let tick = self.tick;
        let due = self.places.asking.iter().filter(|(_, a)| a.next <= tick);
        let due: Vec<EntityId> = due.map(|(player, _)| *player).collect();
        for player in due {
            let row = self.worlds.with_row(player, |r| Arc::clone(&r.permissions));
            let waits = row.map(|p| p.waits().clone()).unwrap_or_default();
            let Some(asking) = self.places.asking.get_mut(&player) else {
                continue;
            };
            if waits.is_empty() {
                self.places.asking.remove(&player);
                continue;
            }
            asking.wait = (asking.wait * 2).min(MOST);
            asking.next = tick + asking.wait;
            if asking.since + LATE <= tick {
                self.alert_unset(waits);
            }
            self.ask_for_permissions(player);
        }
    }

    fn alert_unset(&mut self, plugins: BTreeSet<String>) {
        for plugin in plugins {
            let seen = &mut self.diagnostics.unset_permissions;
            let last = seen.insert(plugin.clone(), self.tick);
            if last.is_none_or(|at| at + CALM <= self.tick) {
                tracing::error!(
                    target: "orewyn::alert",
                    { plugin.id = %plugin },
                    "a permission plugin does not set permissions; players who join run no command"
                );
            }
        }
    }

    /// After a reload: what a plugin that is gone said and was awaited for goes, and a new one
    /// is asked about the players who are online.
    pub(crate) fn settle_permission_plugins(&mut self, before: &BTreeSet<String>) {
        let now = self.permission_plugins();
        if *before == now {
            return;
        }
        let online: Vec<EntityId> = self.players.values().copied().collect();
        for player in online {
            let mut changed = false;
            self.worlds.set_client(player, |r| {
                changed = Arc::make_mut(&mut r.permissions).keep(&now);
            });
            if changed {
                self.send_tree(player);
            }
            if now.difference(before).next().is_some() {
                self.ask_for_permissions(player);
            }
        }
    }
}
