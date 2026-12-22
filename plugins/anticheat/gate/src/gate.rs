//! The login gate: refuses bot attacks before they reach play.
//!
//! Two rules, from the anti-bot plugins that guard proxies and servers:
//! - **Burst**: one address that logs in too often in a short time is a
//!   reconnecting bot or a client that hops accounts.
//! - **Flood**: many logins at once across all addresses is a bot attack.
//!   During one, only names that got in before may log in, and every
//!   attempt keeps the lockdown going.
//!
//! All state is in memory and bounded: the gate runs at instance scope,
//! because the login event has no world.

use alloc::collections::{BTreeSet, VecDeque};
use alloc::string::String;

/// The limits of the gate; the admin sets them in the plugin's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Ticks that a login counts for (`window-ticks`, default five seconds).
    pub window: u64,
    /// Logins from one address in the window before the next is refused
    /// (`per-address`, default 3). 0 turns the burst rule off.
    pub per_address: usize,
    /// Logins from all addresses in the window that start a lockdown
    /// (`flood`, default 10). 0 turns the flood rule off.
    pub flood: usize,
    /// Ticks that a lockdown lasts after the last flood (`lockdown-ticks`,
    /// default one minute).
    pub lockdown: u64,
    /// Ticks after the start in which a flood starts no lockdown
    /// (`start-grace-ticks`, default one minute): after a restart every player
    /// comes back at once, and the gate knows no names yet.
    pub start_grace: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            window: 100,
            per_address: 3,
            flood: 10,
            lockdown: 1200,
            start_grace: 1200,
        }
    }
}
/// The most attempts kept. More are a flood anyway.
const MAX_RECENT: usize = 4096;
/// The most names kept as known.
///
/// ponytail: names are remembered in memory only and lost on restart.
/// Upgrade path: the cluster player data of 0.6.2.
const MAX_KNOWN: usize = 10_000;

/// Why a login was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// Too many logins from one address.
    Burst,
    /// A bot attack is going on and the name is new.
    Flood,
}

impl Refusal {
    /// The text the refused player reads.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Burst => "Too many logins from your address. Wait a few seconds and try again.",
            Self::Flood => "The server is under a bot attack. Try again in a minute.",
        }
    }
}

/// The memory of the gate.
#[derive(Debug, Default)]
pub struct Gate {
    /// The limits in force.
    pub limits: Limits,
    recent: VecDeque<(u64, String)>,
    known: BTreeSet<String>,
    lockdown_until: u64,
}

impl Gate {
    /// Decides one login at `tick`. Every attempt counts, refused or not.
    ///
    /// # Errors
    ///
    /// The [`Refusal`] when the login is refused.
    pub fn admit(&mut self, tick: u64, address: &str, name: &str) -> Result<(), Refusal> {
        while self
            .recent
            .front()
            .is_some_and(|(t, _)| tick.saturating_sub(*t) >= self.limits.window)
        {
            self.recent.pop_front();
        }
        let from_address = self.recent.iter().filter(|(_, a)| a == address).count();
        if self.recent.len() == MAX_RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back((tick, address.into()));
        let limits = self.limits;
        if limits.flood > 0 && tick >= limits.start_grace && self.recent.len() > limits.flood {
            self.lockdown_until = tick.saturating_add(limits.lockdown);
        }
        if limits.per_address > 0 && from_address >= limits.per_address {
            return Err(Refusal::Burst);
        }
        if tick < self.lockdown_until && !self.known.contains(name) {
            return Err(Refusal::Flood);
        }
        if self.known.len() < MAX_KNOWN {
            self.known.insert(name.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use alloc::format;

    use super::*;

    /// A gate whose start grace is over.
    fn running() -> Gate {
        let mut gate = Gate::default();
        gate.limits.start_grace = 0;
        gate
    }

    #[test]
    fn players_who_come_back_after_a_restart_get_in_and_are_known_afterwards() {
        let mut gate = Gate::default();
        let back = |i: u64| (format!("10.1.0.{i}"), format!("player{i}"));
        for i in 0..50 {
            let (address, name) = back(i);
            assert_eq!(gate.admit(40 + i, &address, &name), Ok(()));
        }
        for i in 0..50 {
            let (address, name) = back(i);
            assert_eq!(gate.admit(2000 + i, &address, &name), Ok(()));
        }
        assert_eq!(
            gate.admit(2050, "10.9.9.9", "newcomer"),
            Err(Refusal::Flood)
        );
    }

    #[test]
    fn the_fourth_login_from_one_address_in_five_seconds_is_refused() {
        let mut gate = Gate::default();
        for t in 0..3 {
            assert_eq!(gate.admit(t, "10.0.0.1", "alice"), Ok(()));
        }
        assert_eq!(gate.admit(3, "10.0.0.1", "alice"), Err(Refusal::Burst));
        assert_eq!(gate.admit(4, "10.0.0.2", "bob"), Ok(()));
        assert_eq!(gate.admit(200, "10.0.0.1", "alice"), Ok(()));
    }

    #[test]
    fn a_flood_refuses_new_names_and_lets_known_names_in() {
        let mut gate = running();
        assert_eq!(gate.admit(0, "10.0.0.1", "alice"), Ok(()));
        let mut refused = 0;
        for i in 0..20u64 {
            if gate
                .admit(500 + i, &format!("10.1.0.{i}"), &format!("bot{i}"))
                .is_err()
            {
                refused += 1;
            }
        }
        assert_eq!(refused, 10);
        assert_eq!(gate.admit(530, "10.0.0.1", "alice"), Ok(()));
        assert_eq!(gate.admit(531, "10.9.9.9", "newcomer"), Err(Refusal::Flood));
    }

    #[test]
    fn zero_turns_a_rule_off() {
        let mut gate = Gate::default();
        gate.limits.per_address = 0;
        gate.limits.flood = 0;
        for t in 0..50u64 {
            assert_eq!(gate.admit(t, "10.0.0.1", &format!("p{t}")), Ok(()));
        }
    }

    #[test]
    fn the_lockdown_ends_a_minute_after_the_flood() {
        let mut gate = running();
        for i in 0..11u64 {
            let _ = gate.admit(i, &format!("10.1.0.{i}"), &format!("bot{i}"));
        }
        assert_eq!(gate.admit(20, "10.9.9.9", "newcomer"), Err(Refusal::Flood));
        assert_eq!(
            gate.admit(20 + Limits::default().lockdown + 1, "10.9.9.9", "newcomer"),
            Ok(())
        );
    }
}
