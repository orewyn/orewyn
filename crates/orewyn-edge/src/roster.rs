//! The players in play, as other connections need them: the profile and the
//! entity ID. The kernel names players by UUID; this fills in the rest.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use super::directory::{MAX_LISTED, fits};
use crate::net::auth::session::Profile;
use crate::protocol::Uuid;
use crate::protocol::generated::types::ChatSessionData;
use tokio::sync::watch;

/// One player in play.
#[derive(Debug, Clone)]
pub struct Member {
    /// Their entity ID.
    pub entity_id: i32,
    /// Their name, UUID and properties.
    pub profile: Profile,
    /// The visible skin parts, from the client's settings.
    pub skin_parts: u8,
    /// Whether the server list may name them, from the client's settings.
    pub allows_listing: bool,
    /// Whether a plugin unlisted them from everyone, as the kernel says.
    pub vanished: bool,
    /// The name that a plugin has others see, as the kernel says.
    pub nickname: Option<String>,
}

impl Member {
    /// The name that others know them by.
    fn shown_name(&self) -> &str {
        self.nickname.as_ref().unwrap_or(&self.profile.name)
    }
}

/// Who is in play.
#[derive(Debug, Default)]
pub struct Roster {
    members: Mutex<BTreeMap<Uuid, Member>>,
    /// The players of other proxies that this one has been told of, each with
    /// the number of their stay. They are shown, but not counted or listed to pings.
    others: Mutex<BTreeMap<Uuid, (u64, Member)>>,
    /// The chat session of each player that has one, checked here.
    sessions: Mutex<BTreeMap<Uuid, ChatSessionData>>,
    new_session: watch::Sender<()>,
}

impl Roster {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<Uuid, Member>> {
        self.members.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn others(&self) -> std::sync::MutexGuard<'_, BTreeMap<Uuid, (u64, Member)>> {
        self.others.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes in a player of another proxy. The same stay keeps its entity ID, and
    /// a card of an earlier stay that arrives late changes nothing. The limits of
    /// the player list hold here too: a game instance names these players.
    pub fn introduce(&self, stay: u64, member: Member) {
        if !fits(&(&member.profile.name, &member.profile.properties)) {
            return;
        }
        let mut others = self.others();
        let uuid = member.profile.id;
        let full = others.len() >= MAX_LISTED;
        if others.get(&uuid).map_or(!full, |(known, _)| *known < stay) {
            others.insert(uuid, (stay, member));
        }
    }

    /// Forgets a player of another proxy, unless a later stay of them is known.
    pub fn forget(&self, uuid: Uuid, stay: u64) {
        let mut others = self.others();
        if others.get(&uuid).is_some_and(|(known, _)| *known == stay) {
            others.remove(&uuid);
        }
    }

    pub(crate) fn add(&self, member: Member) {
        // A new connection announces a new session.
        self.sessions().remove(&member.profile.id);
        self.lock().insert(member.profile.id, member);
    }

    /// The player `uuid`, of this proxy or another.
    pub fn get(&self, uuid: Uuid) -> Option<Member> {
        let own = self.lock().get(&uuid).cloned();
        own.or_else(|| self.others().get(&uuid).map(|(_, member)| member.clone()))
    }

    /// The chat session of `uuid`, to verify what they sign.
    pub(crate) fn chat_session(&self, uuid: Uuid) -> Option<ChatSessionData> {
        self.sessions().get(&uuid).cloned()
    }

    /// The players with a chat session.
    pub(crate) fn chat_sessions(&self) -> Vec<(Uuid, ChatSessionData)> {
        let sessions = self.sessions();
        sessions.iter().map(|(u, s)| (*u, s.clone())).collect()
    }

    pub(crate) fn set_chat_session(&self, uuid: Uuid, session: ChatSessionData) {
        self.sessions().insert(uuid, session);
        self.new_session.send_replace(());
    }

    /// Changes when a player gets a chat session.
    pub(crate) fn watch_chat_sessions(&self) -> watch::Receiver<()> {
        self.new_session.subscribe()
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, BTreeMap<Uuid, ChatSessionData>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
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

    pub(crate) fn set_nickname(&self, uuid: Uuid, nickname: Option<String>) {
        if let Some(member) = self.lock().get_mut(&uuid) {
            member.nickname = nickname;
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
                    (m.profile.id, m.shown_name().to_owned())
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
            .map(|m| m.shown_name().to_owned())
            .collect();
        names.sort_unstable();
        names
    }

    /// Removes a player, unless a newer connection of the same player took its place.
    pub(crate) fn remove(&self, uuid: Uuid, entity_id: i32) {
        let mut members = self.lock();
        if members.get(&uuid).is_some_and(|m| m.entity_id == entity_id) {
            members.remove(&uuid);
            self.sessions().remove(&uuid);
        }
    }
}

#[cfg(test)]
mod tests;
