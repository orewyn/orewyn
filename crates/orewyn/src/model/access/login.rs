//! Who may join, and who gave a ban.

use std::net::IpAddr;

use uuid::Uuid;

use super::Access;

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
    /// Why a player at an address may not join, if so. Operators pass the whitelist.
    #[must_use]
    pub fn refusal(&self, player: Uuid, address: IpAddr) -> Option<Refusal> {
        self.read(|l| {
            if let Some(b) = l.banned.get(&player).filter(|b| b.entry.active()) {
                return Some(Refusal::Banned(b.entry.reason.clone()));
            }
            if let Some(b) = l.banned_ips.get(&address).filter(|b| b.entry.active()) {
                return Some(Refusal::BannedAddress(b.entry.reason.clone()));
            }
            let listed = l.whitelist.contains_key(&player) || l.ops.contains_key(&player);
            (self.live.use_allowlist() && !listed).then_some(Refusal::NotWhitelisted)
        })
    }
}
