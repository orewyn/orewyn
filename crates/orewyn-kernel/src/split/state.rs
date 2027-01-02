//! The tables of [`State`] that split by world.

use std::collections::BTreeSet;

use super::entities::EntityTables;
use super::players::PlayerTables;
use super::worlds::WorldTables;
use super::{Part, Saves, Split};
use crate::kernel::tick::State;

impl State {
    /// Part `index` of `of`, which holds `worlds`, their players and what their saves keep.
    pub(crate) fn part(&self, worlds: BTreeSet<String>, index: u64, of: u64) -> Part {
        let mut part = Part::new(worlds, &self.members, index, of);
        let env = &self.commands;
        part.saves = Saves {
            clocks: Saves::of(&part, &env.clocks, |s| &s.id),
            rules: Saves::of(&part, &env.rules, |s| &s.id),
            borders: Saves::of(&part, &env.borders, |s| &s.id),
            weather: Saves::of(&part, &env.weather, |s| &s.id),
        };
        part.shown = self.tracking.shown_in(&part);
        part
    }

    /// Takes the tables of `part` out.
    #[allow(
        clippy::too_many_lines,
        clippy::unneeded_field_pattern,
        reason = "one line for each field of State: a new field must say how it splits"
    )]
    pub(crate) fn split_tables(
        &mut self,
        part: &mut Part,
    ) -> (PlayerTables, WorldTables, EntityTables) {
        let Self {
            players,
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
            moves,
            acts,
            entity_acts,
            news,
            play,
            sends,
            activity,
            chunks,
            portals,
            blocks,
            inventories,
            clocks,
            rules,
            borders,
            weather,
            // Keyed by entity.
            tracking,
            entities,
            npcs,
            projectiles,
            // The rest of what the steps write.
            staged,
            vibrations,
            functions,
            pending_events,
            // Of the worlds, and of no step that runs for one: they split with the whole.
            worlds: _,
            templates: _,
            reads: _,
            charts: _,
            paths: _,
            // Shared: a pointer or `Copy`, so a part takes them at no cost. The steps of a
            // world never write them. What does runs on the tick thread outside those steps,
            // and copies what a pointer still shares (`Arc::make_mut`). Handles and
            // statistics are written behind their own lock or atomic.
            cfg: _,
            tick: _,
            handles: _,
            pool: _,
            routes: _,
            catalog: _,
            registry: _,
            inspector: _,
            stats: _,
            player_settings: _,
            ticking: _,
            commands: _,
            plugin_commands: _,
            spec_tables: _,
            roster: _,
            // Of the instance: they stay. `slots` and `claims` are lent to a part that
            // calls plugins.
            store: _,
            events: _,
            slots: _,
            claims: _,
            graph: _,
            trapped: _,
            reload: _,
            parked: _,
            data_load: _,
            pending_joins: _,
            offered: _,
            inboxes: _,
            diagnostics: _,
            tick_times: _,
            next_event: _,
            deferred: _,
            places: _,
            rank: _,
            bands: _,
            max_child_depth: _,
            addresses: _,
            consoles: _,
            asked: _,
            lookups: _,
            locating: _,
            placements: _,
            held: _,
            pregeneration: _,
            health: _,
            tap: _,
            // A cache that the next tick fills again.
            spawning: _,
            intake: _,
            backlog: _,
            // Only a cache: a part makes its own.
            world_names: _,
        } = self;
        // The tables of the entities first: what else is keyed by entity asks them.
        part.entities = entities.all.split(part);
        let mut entity_tables = EntityTables {
            entities: entities.split(part),
            npcs: npcs.split(part),
            projectiles: projectiles.split(part),
            tracking: tracking.split(part),
        };
        let players = PlayerTables {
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
            moves: moves.split(part),
            acts: acts.split(part),
            entity_acts: entity_acts.split(part),
            news: news.split(part),
            play: play.split(part),
            sends: sends.split(part),
            rewards: functions.rewards.split(part),
        };
        let worlds = WorldTables {
            chunks: chunks.split(part),
            activity: activity.split(part),
            portals: portals.split(part),
            blocks: blocks.split(part),
            inventories: inventories.split(part),
            clocks: clocks.split(part),
            rules: rules.split(part),
            borders: borders.split(part),
            weather: weather.split(part),
            staged: staged.split(part),
            vibrations: vibrations.split(part),
            pending_events: pending_events.split(part),
        };
        entity_tables.entities.all = std::mem::take(&mut part.entities);
        (players, worlds, entity_tables)
    }

    /// Splits every table off and puts it back, so that every test of a debug build runs
    /// through the split. One part of all worlds keeps the order of every list.
    #[cfg(debug_assertions)]
    pub(crate) fn round_trip_split(&mut self) {
        let mut worlds: BTreeSet<String> = self.worlds.list().into_iter().collect();
        worlds.extend(self.members.values().chain(self.chunks.keys()).cloned());
        // An event of a world that just unloaded keeps its place too.
        worlds.extend(self.pending_events.iter().map(|e| e.world.clone()));
        let mut part = self.part(worlds, 0, 1);
        let (players, worlds, entities) = self.split_tables(&mut part);
        self.join_players(players);
        self.join_worlds(worlds);
        self.join_entities(entities);
    }
}
