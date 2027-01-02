//! The tab list: every player of the instance, with the header and footer, as each
//! viewer sees it ([ADR-0362](../../../../docs/adr/ADR-0362-plugins-control-the-tab-list.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{GameMode, PlayerCommand, TabEntry, TabListing, Text, Tracked};
use uuid::Uuid;

use super::hidden::Hidden;
use super::outbox::Outbox;
use super::profiles::Profiles;
use super::scene::Player;
use super::tab_overrides::{Headers, Overrides};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::TabChange;

/// What one client was told, and at which version.
#[derive(Debug, Default)]
struct Told {
    at: u64,
    entries: BTreeMap<EntityId, TabListing>,
    header: Option<Headers>,
    /// Whether the edge was told to leave this player out of the ping and Query.
    vanished: bool,
}

#[derive(Debug, Default)]
pub(crate) struct TabList {
    roster: BTreeMap<EntityId, (Uuid, GameMode)>,
    /// Rises when the roster or what plugins and the join event set changes.
    version: u64,
    /// The version of the list that everyone sees, as last published.
    published: u64,
    told: BTreeMap<EntityId, Told>,
    /// The header and footer that the join event resolved for each player.
    joined: BTreeMap<EntityId, Headers>,
    overrides: Overrides,
}

/// What a client shows of a header and footer: nothing for none.
fn shown(header: Option<Headers>) -> (Text, Text) {
    header.unwrap_or_else(|| (Text::plain(""), Text::plain("")))
}

impl TabList {
    /// The header and footer that a player was last told.
    pub(crate) fn header_told(&self, player: EntityId) -> Option<(Text, Text)> {
        let told = self.told.get(&player)?;
        Some(shown(told.header.clone()))
    }

    /// Whether a player's edge was last told that it is unlisted.
    pub(crate) fn vanished_told(&self, player: EntityId) -> Option<bool> {
        self.told.get(&player).map(|told| told.vanished)
    }

    /// Applies what a plugin asked.
    pub(crate) fn apply(&mut self, plugin: &str, change: TabChange) {
        self.overrides.apply(plugin, change);
        self.version += 1;
    }

    /// Shows vanilla's list again where a plugin that stops had changed it.
    pub(crate) fn drop_plugin(&mut self, plugin: &str) {
        self.overrides.drop_plugin(plugin);
        self.version += 1;
    }

    /// Has every client told again what differs, as after a change of what is hidden.
    pub(crate) fn changed(&mut self) {
        self.version += 1;
    }

    /// Keeps the header and footer that the join event resolved.
    pub(crate) fn joined(&mut self, player: EntityId, header: Text, footer: Text) {
        self.joined.insert(player, (header, footer));
        self.version += 1;
    }

    /// What `viewer` should see: everyone else, and itself once a plugin changed its
    /// own entry, which the client has from its join.
    fn view(
        &self,
        viewer: EntityId,
        told: &Told,
        hidden: &Hidden,
        profiles: &Profiles,
    ) -> BTreeMap<EntityId, TabListing> {
        let roster = self.roster.iter();
        let seen = roster.filter(|(target, _)| !hidden.unlists(viewer, **target));
        let entries = seen.filter_map(|(&target, &(uuid, mode))| {
            let change = self.overrides.entry(viewer, target);
            // The client has its own entry from the join, and keeps its name and skin.
            let other = (target != viewer).then_some(target);
            let nick = other.and_then(|t| profiles.nickname(t));
            let skin = other.and_then(|t| profiles.skin(t));
            let own_and_unchanged = target == viewer
                && change == TabEntry::default()
                && !told.entries.contains_key(&target);
            let entry = TabListing {
                uuid,
                mode,
                name: change.name,
                nick: nick.map(str::to_owned),
                skin: skin.cloned(),
                order: change.order.unwrap_or(0),
                listed: change.listed.unwrap_or(true),
            };
            (!own_and_unchanged).then_some((target, entry))
        });
        entries.collect()
    }

    /// The list as everyone sees it: without those that a plugin unlisted from everyone.
    fn for_everyone(&self, hidden: &Hidden, profiles: &Profiles) -> Vec<TabListing> {
        let entries = self.roster.iter().filter_map(|(&target, &(uuid, mode))| {
            let change = self.overrides.entry_for_everyone(target);
            let listed = change.listed.unwrap_or(true) && !hidden.vanished(uuid);
            listed.then(|| TabListing {
                uuid,
                mode,
                name: change.name,
                nick: profiles.nickname(target).map(str::to_owned),
                skin: profiles.skin(target).cloned(),
                order: change.order.unwrap_or(0),
                listed,
            })
        });
        entries.collect()
    }

    /// Adds what `me` has to be told since `told`, and keeps it there.
    fn tell(
        &self,
        me: &Player,
        told: &mut Told,
        (hidden, profiles): (&Hidden, &Profiles),
        out: &mut Outbox,
        commands: &mut Vec<(EntityId, PlayerCommand)>,
    ) {
        if told.at == self.version {
            return;
        }
        told.at = self.version;
        // ponytail: one who joins again stays named until this pass, under a tick;
        // have the edge read the rules at the join if that matters.
        let vanished = hidden.vanished(me.uuid);
        if vanished != told.vanished {
            told.vanished = vanished;
            commands.push((me.entity, PlayerCommand::Vanished(vanished)));
        }
        let now = self.view(me.entity, told, hidden, profiles);
        let list = out.first(me.entity);
        for (e, entry) in &told.entries {
            if !now.contains_key(e) {
                list.push(Tracked::Unlist(entry.uuid));
            }
        }
        for (e, entry) in &now {
            if told.entries.get(e) != Some(entry) {
                list.push(Tracked::List(Box::new(entry.clone())));
            }
        }
        told.entries = now;
        let header = self.overrides.header(me.entity);
        let header = header.or_else(|| self.joined.get(&me.entity)).cloned();
        if header != told.header {
            told.header.clone_from(&header);
            let (header, footer) = shown(header);
            commands.push((me.entity, PlayerCommand::TabList { header, footer }));
        }
    }
}

impl State {
    /// The changes of the tab list of each client, which open its outbox.
    pub(super) fn tab_list_changes(&mut self, players: &[Player]) -> Outbox {
        let tab = &mut self.tracking.tab;
        // Both are in entity order. A tick in which nobody joins, leaves or changes mode
        // builds no roster.
        let now = || players.iter().map(|p| (p.entity, (p.uuid, p.mode)));
        let changed = !now().eq(tab.roster.iter().map(|(&e, &of)| (e, of)));
        if changed {
            tab.roster = now().collect();
            tab.version += 1;
            let online: BTreeSet<EntityId> = self.players.values().copied().collect();
            tab.overrides.retain_players(&online);
            tab.joined.retain(|e, _| online.contains(e));
            tab.told.retain(|e, _| tab.roster.contains_key(e));
            let names = players.iter().map(|p| self.player_name(p.entity));
            self.events.online_players(names.collect());
        }
        let tab = &mut self.tracking.tab;
        if tab.published != tab.version {
            tab.published = tab.version;
            self.worlds.publish_sight(&self.tracking.hidden.rules);
            self.events
                .list_players(tab.for_everyone(&self.tracking.hidden, &self.tracking.profiles));
        }
        let mut out = Outbox::new(players);
        let mut commands = Vec::new();
        for me in players {
            if tab
                .told
                .get(&me.entity)
                .is_some_and(|t| t.at == tab.version)
            {
                continue;
            }
            let mut told = tab.told.remove(&me.entity).unwrap_or_default();
            tab.tell(
                me,
                &mut told,
                (&self.tracking.hidden, &self.tracking.profiles),
                &mut out,
                &mut commands,
            );
            tab.told.insert(me.entity, told);
        }
        for (player, command) in commands {
            self.send_command(player, command);
        }
        out
    }
}
