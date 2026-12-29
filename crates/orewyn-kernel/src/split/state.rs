//! The tables of [`State`] that are keyed by player.

use std::collections::BTreeMap;

use tokio::sync::mpsc;
use uuid::Uuid;

use super::{Part, Split};
use crate::kernel::actions::Actions;
use crate::kernel::acts::Acts;
use crate::kernel::advancements::Watched;
use crate::kernel::changes::Changes;
use crate::kernel::chunks::Stream;
use crate::kernel::death::Deaths;
use crate::kernel::entity_acts::EntityActs;
use crate::kernel::fakes::Fakes;
use crate::kernel::melee::Melee;
use crate::kernel::pause::PlayState;
use crate::kernel::plugin_progress::News;
use crate::kernel::replay::Sends;
use crate::kernel::rest::Rest;
use crate::kernel::spectate::Cameras;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tracking::Body;
use crate::model::PlayerCommand;

type Statistics = crate::kernel::Shared<crate::model::statistics::Statistics>;

/// The player tables of one part of the state.
#[derive(Default)]
pub(crate) struct PlayerTables {
    players: BTreeMap<Uuid, EntityId>,
    clients: BTreeMap<EntityId, mpsc::Sender<PlayerCommand>>,
    members: BTreeMap<EntityId, String>,
    streams: BTreeMap<EntityId, Stream>,
    statistics: BTreeMap<EntityId, Statistics>,
    advancements: BTreeMap<EntityId, Watched>,
    bodies: BTreeMap<EntityId, Body>,
    cameras: Cameras,
    melee: Melee,
    deaths: Deaths,
    rest: Rest,
    fakes: Fakes,
    changes: Changes,
    actions: Actions,
    acts: Acts,
    entity_acts: EntityActs,
    news: News,
    play: PlayState,
    sends: BTreeMap<EntityId, Sends>,
}

impl State {
    /// Takes the player tables of `part` out.
    #[allow(
        clippy::too_many_lines,
        clippy::unneeded_field_pattern,
        reason = "one line for each field of State: a new field must say how it splits"
    )]
    pub(crate) fn split_players(&mut self, part: &Part) -> PlayerTables {
        let Self {
            players,
            clients,
            members,
            streams,
            statistics,
            advancements,
            bodies,
            cameras,
            melee,
            deaths,
            rest,
            fakes,
            changes,
            actions,
            acts,
            entity_acts,
            news,
            play,
            sends,
            // Keyed by world or by entity: they split with those tables.
            worlds: _,
            staged: _,
            activity: _,
            chunks: _,
            templates: _,
            portals: _,
            moves: _,
            tracking: _,
            entities: _,
            reads: _,
            npcs: _,
            blocks: _,
            projectiles: _,
            charts: _,
            inventories: _,
            paths: _,
            vibrations: _,
            clocks: _,
            rules: _,
            borders: _,
            weather: _,
            // Of the instance: they stay.
            store: _,
            handles: _,
            events: _,
            slots: _,
            claims: _,
            graph: _,
            registry: _,
            pool: _,
            routes: _,
            trapped: _,
            reload: _,
            parked: _,
            pending_events: _,
            data_load: _,
            pending_joins: _,
            pending_switches: _,
            player_settings: _,
            offered: _,
            inboxes: _,
            diagnostics: _,
            tick: _,
            ticking: _,
            cfg: _,
            stats: _,
            tick_times: _,
            catalog: _,
            inspector: _,
            next_event: _,
            deferred: _,
            places: _,
            rank: _,
            bands: _,
            max_child_depth: _,
            commands: _,
            addresses: _,
            plugin_commands: _,
            spec_tables: _,
            consoles: _,
            asked: _,
            lookups: _,
            functions: _,
            locating: _,
            placements: _,
            held: _,
            pregeneration: _,
            health: _,
            tap: _,
            intake: _,
            backlog: _,
        } = self;
        PlayerTables {
            players: players
                .extract_if(.., |_, player| part.has(*player))
                .collect(),
            clients: clients.split(part),
            members: members.split(part),
            streams: streams.split(part),
            statistics: statistics.split(part),
            advancements: advancements.split(part),
            bodies: bodies.split(part),
            cameras: cameras.split(part),
            melee: melee.split(part),
            deaths: deaths.split(part),
            rest: rest.split(part),
            fakes: fakes.split(part),
            changes: changes.split(part),
            actions: actions.split(part),
            acts: acts.split(part),
            entity_acts: entity_acts.split(part),
            news: news.split(part),
            play: play.split(part),
            sends: sends.split(part),
        }
    }

    /// Takes them back.
    pub(crate) fn join_players(&mut self, tables: PlayerTables) {
        let PlayerTables {
            mut players,
            // copy: split and join each name every field, so that a new one needs both
            clients,
            members,
            streams,
            statistics,
            advancements,
            bodies,
            cameras,
            melee,
            deaths,
            rest,
            fakes,
            changes,
            actions,
            acts,
            entity_acts,
            news,
            play,
            sends,
        } = tables;
        self.players.append(&mut players);
        self.clients.join(clients);
        self.members.join(members);
        self.streams.join(streams);
        self.statistics.join(statistics);
        self.advancements.join(advancements);
        self.bodies.join(bodies);
        self.cameras.join(cameras);
        self.melee.join(melee);
        self.deaths.join(deaths);
        self.rest.join(rest);
        self.fakes.join(fakes);
        self.changes.join(changes);
        self.actions.join(actions);
        self.acts.join(acts);
        self.entity_acts.join(entity_acts);
        self.news.join(news);
        self.play.join(play);
        self.sends.join(sends);
    }

    /// Splits every player table off and puts it back, so that every test of a debug build
    /// runs through the split. One part of all worlds keeps the order of every list.
    #[cfg(debug_assertions)]
    pub(crate) fn round_trip_players(&mut self) {
        let worlds = self.members.values().chain(self.chunks.keys());
        let part = Part::new(worlds.cloned().collect(), &self.members, 0, 1);
        let tables = self.split_players(&part);
        self.join_players(tables);
    }
}
