//! The tab list: every player of the instance.

use std::collections::BTreeMap;

use crate::model::{GameMode, Tracked};
use uuid::Uuid;

use super::deliver::Outbox;
use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

type Entries = BTreeMap<EntityId, (Uuid, GameMode)>;

#[derive(Debug, Default)]
pub(super) struct TabList {
    roster: Entries,
    /// Rises when the roster changes.
    version: u64,
    /// What each client was told, and at which version.
    told: BTreeMap<EntityId, (u64, Entries)>,
}

impl State {
    /// The changes of the tab list of each client, which open its outbox.
    pub(super) fn tab_list_changes(&mut self, players: &[Player]) -> Outbox {
        let tab = &mut self.tracking.tab;
        let roster: Entries = players
            .iter()
            .map(|p| (p.entity, (p.uuid, p.mode)))
            .collect();
        if roster != tab.roster {
            tab.roster = roster;
            tab.version += 1;
        }
        tab.told.retain(|e, _| tab.roster.contains_key(e));
        let mut out = Outbox::default();
        for me in players {
            let (at, told) = tab.told.entry(me.entity).or_default();
            if *at == tab.version {
                continue;
            }
            *at = tab.version;
            let mut now = tab.roster.clone();
            now.remove(&me.entity);
            let list = out.first(me.entity);
            for (e, (uuid, _)) in told.iter() {
                if !now.contains_key(e) {
                    list.push(Tracked::Unlist(*uuid));
                }
            }
            for (e, &(uuid, mode)) in &now {
                if told.get(e) != Some(&(uuid, mode)) {
                    list.push(Tracked::List { uuid, mode });
                }
            }
            *told = now;
        }
        out
    }
}
