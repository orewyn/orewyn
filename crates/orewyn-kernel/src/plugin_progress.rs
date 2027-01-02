//! Statistics and advancements as plugins see them: what they change, and the events that
//! tell them of a change
//! ([ADR-0379](../../../docs/adr/ADR-0379-plugins-change-progress.md)).

use std::sync::Arc;

use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::wire::Body;
use crate::kernel::split::{Part, Split, rows};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Announcement;
use crate::model::statistics::StatType;

/// A player completed an advancement. A cancel stops its chat message.
pub(crate) const DONE: &str = "orewyn:advancement/done";
/// A plugin revoked an advancement, or a criterion of it.
const REVOKE: &str = "orewyn:advancement/revoke";
/// A statistic changed.
const STATISTIC: &str = "orewyn:statistic/change";

/// The counters of time, which the instance or a plugin adds to in every tick.
const TIMES: [&str; 5] = [
    "minecraft:play_time",
    "minecraft:total_world_time",
    "minecraft:time_since_death",
    "minecraft:time_since_rest",
    "minecraft:sneak_time",
];

/// What the next tick tells plugins.
#[derive(Debug, Default)]
pub(crate) struct News {
    pub(crate) statistics: Vec<(EntityId, StatType, Arc<str>, i32, i32)>,
    /// The player, the event and the rest of its payload.
    pub(crate) facts: Vec<(EntityId, &'static str, Vec<u8>)>,
    pub(crate) completed: Vec<(EntityId, String, Option<Announcement>)>,
    pub(crate) revoked: Vec<(EntityId, String)>,
    /// The messages of the completions that this tick's events decide on, by ticket.
    asked: Vec<Option<(EntityId, Announcement)>>,
}

impl State {
    /// Keeps a counted change for the plugins that listen. Distances and counters of time
    /// change all the time and are left out, whoever counts them.
    pub(crate) fn tell_statistic(
        &mut self,
        player: EntityId,
        kind: StatType,
        key: Arc<str>,
        value: i32,
        amount: i32,
    ) {
        if key.ends_with("_one_cm") || TIMES.contains(&&*key) || !self.watched(STATISTIC) {
            return;
        }
        let change = (player, kind, key, value, amount);
        self.news.statistics.push(change);
    }

    /// An advancement was completed. Without a listener its message goes out at once,
    /// else when the event of the next tick was not cancelled.
    pub(crate) fn tell_completed(
        &mut self,
        player: EntityId,
        id: String,
        announcement: Option<Announcement>,
    ) {
        if self.watched(DONE) {
            self.news.completed.push((player, id, announcement));
        } else if let Some(announcement) = announcement {
            self.announce(player, &announcement);
        }
    }

    pub(crate) fn change_statistic(
        &mut self,
        player: EntityId,
        kind: StatType,
        number: i32,
        value: i32,
        add: bool,
    ) {
        let Some(statistics) = self.statistics.get(&player) else {
            return;
        };
        let amount = if add {
            value
        } else {
            value.saturating_sub(statistics.lock().get_number(kind, number))
        };
        if amount != 0 {
            self.add_statistic(player, kind, number, amount);
        }
    }

    pub(crate) fn change_advancement(
        &mut self,
        player: EntityId,
        id: &str,
        criterion: Option<&str>,
        grant: bool,
    ) {
        let Some(watched) = self.advancements.get(&player) else {
            return;
        };
        let progress = watched.progress.clone();
        if grant {
            let completed = progress.lock().grant(id, criterion);
            match completed {
                Ok(completed) => completed.into_iter().for_each(|e| self.pay(player, e)),
                Err(why) => tracing::warn!(exception.message = %why, "cannot grant an advancement"),
            }
            return;
        }
        let revoked = progress.lock().revoke(id, criterion);
        match revoked {
            Ok(true) if self.watched(REVOKE) => {
                self.news.revoked.push((player, id.to_owned()));
            }
            Ok(_) => {}
            Err(why) => tracing::warn!(exception.message = %why, "cannot revoke an advancement"),
        }
    }

    /// The events of what the last tick kept. Each payload starts with the player's handle.
    pub(crate) fn progress_events(&mut self) -> Vec<New> {
        let mut events = Vec::new();
        self.news.asked.clear();
        for (player, id, announcement) in std::mem::take(&mut self.news.completed) {
            if !self.clients.contains_key(&player) {
                continue;
            }
            let ticket = u32::try_from(self.news.asked.len()).unwrap_or(u32::MAX);
            self.news.asked.push(announcement.map(|a| (player, a)));
            let rest = [&ticket.to_le_bytes()[..], id.as_bytes()].concat();
            events.push(self.player_event(DONE, player, &rest));
        }
        for (player, id) in std::mem::take(&mut self.news.revoked) {
            if self.clients.contains_key(&player) {
                events.push(self.player_event(REVOKE, player, id.as_bytes()));
            }
        }
        for (player, kind, key, value, amount) in std::mem::take(&mut self.news.statistics) {
            if !self.clients.contains_key(&player) {
                continue;
            }
            let kind = [kind as u8];
            let rest = [
                &kind[..],
                &value.to_le_bytes(),
                &amount.to_le_bytes(),
                key.as_bytes(),
            ]
            .concat();
            events.push(self.player_event(STATISTIC, player, &rest));
        }
        for (player, event, rest) in std::mem::take(&mut self.news.facts) {
            if self.clients.contains_key(&player) {
                events.push(self.player_event(event, player, &rest));
            }
        }
        events
    }

    /// An event about a player, whose payload starts with the player's handle.
    pub(crate) fn player_event(
        &mut self,
        event: &'static str,
        player: EntityId,
        rest: &[u8],
    ) -> New {
        let handle = self.handles.ensure(player);
        let payload = [
            &handle.slot.to_le_bytes()[..],
            &handle.generation.to_le_bytes(),
            rest,
        ]
        .concat();
        New {
            event: event.into(),
            world: self.world_of(player),
            body: Body::Custom(payload),
            reply: None,
        }
    }

    /// Sends the message of a completion that no plugin cancelled.
    pub(crate) fn apply_completed(&mut self, payload: &[u8]) -> Applied {
        let ticket = payload.get(8..12).and_then(|b| b.try_into().ok());
        let ticket = ticket.and_then(|b| usize::try_from(u32::from_le_bytes(b)).ok());
        let asked = ticket.and_then(|t| self.news.asked.get_mut(t)?.take());
        if let Some((player, announcement)) = asked {
            self.announce(player, &announcement);
        }
        Applied::Ok(Vec::new())
    }
}

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field must say how it splits"
)]
impl Split for News {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            statistics,
            completed,
            revoked,
            facts,
            // The tick thread fills and empties it around the events.
            asked: _,
        } = self;
        Self {
            statistics: rows(statistics, |row| part.has(row.0)),
            completed: rows(completed, |row| part.has(row.0)),
            revoked: revoked.split(part),
            facts: rows(facts, |row| part.has(row.0)),
            asked: Vec::new(),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            statistics,
            completed,
            revoked,
            asked,
            facts,
        } = other;
        self.statistics.extend(statistics);
        self.completed.extend(completed);
        self.revoked.join(revoked);
        self.facts.extend(facts);
        self.asked.extend(asked);
    }
}
