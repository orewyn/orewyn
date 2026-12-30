//! Who may join, and who gave a ban.

use std::collections::BTreeSet;
use std::net::IpAddr;

use uuid::Uuid;

use super::{Access, Lists};

/// The entries whose removal can cost a player their place: the whitelist,
/// and the operators, who join past it.
pub(super) fn listed(lists: &Lists) -> BTreeSet<(bool, Uuid)> {
    let whitelist = lists.whitelist.keys().map(|id| (false, *id));
    whitelist
        .chain(lists.ops.keys().map(|id| (true, *id)))
        .collect()
}

/// Who gave a ban.
#[derive(Debug, Clone, Copy)]
pub struct BanBy<'a> {
    /// The name of the operator, or `Server` for the console.
    pub source: &'a str,
    /// Why.
    pub reason: &'a str,
}

/// Why a player may not join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Banned, with the reason.
    Banned(String),
    /// The address is banned, with the reason.
    BannedAddress(String),
    /// The whitelist is on and the player is not on it.
    NotWhitelisted,
}

impl Access {
    /// Whether anybody is an operator.
    #[must_use]
    pub fn has_operators(&self) -> bool {
        self.read(|l| !l.ops.is_empty())
    }

    /// Whether `enforce-whitelist` sends this player away. As in vanilla, an
    /// operator who is not on the whitelist has to go too.
    #[must_use]
    pub fn unlisted(&self, player: Uuid) -> bool {
        let on = self.live.enforce_allowlist() && self.live.use_allowlist();
        on && !self.read(|l| l.whitelist.contains_key(&player))
    }

    /// The message key of the ban of a player or of their address, if one holds.
    #[must_use]
    pub fn banned(&self, player: Uuid, address: Option<IpAddr>) -> Option<&'static str> {
        let now = self.clock.wall();
        self.read(|l| {
            if l.banned.get(&player).is_some_and(|b| b.entry.active(now)) {
                return Some("multiplayer.disconnect.banned");
            }
            let ip = address.and_then(|ip| l.banned_ips.get(&ip));
            ip.is_some_and(|b| b.entry.active(now))
                .then_some("multiplayer.disconnect.ip_banned")
        })
    }

    /// Why a player at an address may not join, if so. Operators pass the whitelist.
    #[must_use]
    pub fn refusal(&self, player: Uuid, address: IpAddr) -> Option<Refusal> {
        let now = self.clock.wall();
        self.read(|l| {
            if let Some(b) = l.banned.get(&player).filter(|b| b.entry.active(now)) {
                return Some(Refusal::Banned(b.entry.reason.clone()));
            }
            if let Some(b) = l.banned_ips.get(&address).filter(|b| b.entry.active(now)) {
                return Some(Refusal::BannedAddress(b.entry.reason.clone()));
            }
            let listed = l.whitelist.contains_key(&player) || l.ops.contains_key(&player);
            (self.live.use_allowlist() && !listed).then_some(Refusal::NotWhitelisted)
        })
    }
}
