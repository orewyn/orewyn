//! The players in play, as other connections need them: the profile and the
//! entity ID. The kernel names players by UUID; this fills in the rest.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use crate::net::auth::session::Profile;
use crate::protocol::Uuid;

/// One player in play.
#[derive(Debug, Clone)]
pub(crate) struct Member {
    pub entity_id: i32,
    pub profile: Profile,
    /// The visible skin parts, from the client's settings.
    pub skin_parts: u8,
    /// Whether the server list may name them, from the client's settings.
    pub allows_listing: bool,
    /// Whether a plugin unlisted them from everyone, as the kernel says.
    pub vanished: bool,
}

/// Who is in play.
#[derive(Debug, Default)]
pub(crate) struct Roster(Mutex<BTreeMap<Uuid, Member>>);

impl Roster {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<Uuid, Member>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn add(&self, member: Member) {
        self.lock().insert(member.profile.id, member);
    }

    pub(crate) fn get(&self, uuid: Uuid) -> Option<Member> {
        self.lock().get(&uuid).cloned()
    }

    pub(crate) fn set_listing(&self, uuid: Uuid, allows: bool) {
        if let Some(member) = self.lock().get_mut(&uuid) {
            member.allows_listing = allows;
        }
    }

    pub(crate) fn set_vanished(&self, uuid: Uuid, vanished: bool) {
        if let Some(member) = self.lock().get_mut(&uuid) {
            member.vanished = vanished;
        }
    }

    /// How many players the server list and Query do not count.
    pub(crate) fn vanished(&self) -> u32 {
        let members = self.lock();
        let vanished = members.values().filter(|m| m.vanished).count();
        u32::try_from(vanished).unwrap_or(u32::MAX)
    }

    /// The players as a server list may name them.
    pub(crate) fn listed(&self) -> Vec<(Uuid, String)> {
        let listed = self.lock();
        listed
            .values()
            .filter(|m| !m.vanished)
            .map(|m| {
                if m.allows_listing {
                    (m.profile.id, m.profile.name.clone())
                } else {
                    (Uuid::nil(), "Anonymous Player".to_owned())
                }
            })
            .collect()
    }

    /// The names of the players that Query gives, sorted.
    pub(crate) fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .lock()
            .values()
            .filter(|m| !m.vanished)
            .map(|m| m.profile.name.clone())
            .collect();
        names.sort_unstable();
        names
    }

    /// Removes a player, unless a newer connection of the same player took its place.
    pub(crate) fn remove(&self, uuid: Uuid, entity_id: i32) {
        let mut members = self.lock();
        if members.get(&uuid).is_some_and(|m| m.entity_id == entity_id) {
            members.remove(&uuid);
        }
    }
}
