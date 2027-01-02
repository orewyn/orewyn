//! What each client is told about others: once a tick, after the changes of the tick, the tab
//! list, the entities in its view and the locator bar
//! ([ADR-0151](../../../../docs/adr/ADR-0151-player-visibility-and-game-modes.md),
//! [ADR-0239](../../../../docs/adr/ADR-0239-tracking-in-the-tick.md)).
//!
//! `ponytail:` one command for each watcher, built on the tick thread. Upgrade path: a tracker for
//! each region on the pool, when tracking shows up in tick times.

mod body;
mod camera;
pub(crate) mod chunked;
mod deliver;
mod disguise;
mod gear;
mod hidden;
mod leashes;
mod loose_scene;
mod npcs;
mod outbox;
mod outline;
mod placed;
mod profiles;
mod redescribed;
pub(crate) mod rules;
mod scene;
mod seats;
mod source;
mod split;
mod swings;
mod tab_list;
mod tab_overrides;
mod waypoints;

pub(crate) use source::air_metadata;

use std::collections::BTreeMap;

use crate::model::{PlayerCommand, Stance, Tracked};

use crate::kernel::entity_tracking::Tracker;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What the kernel keeps about each player's body.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Body {
    pub stance: Stance,
    /// What the last move packet said.
    pub on_ground: bool,
    /// The client holds the forward key.
    pub pushing: bool,
    /// The ticks of the glide that goes on.
    pub glided: u32,
}

/// What tracking keeps between ticks.
#[derive(Debug, Default)]
pub(crate) struct Tracking {
    /// The tracker of each world that has entities.
    trackers: BTreeMap<String, Tracker>,
    pub(crate) tab: tab_list::TabList,
    hidden: hidden::Hidden,
    pub(crate) profiles: profiles::Profiles,
    outlines: outline::Outlines,
    pub(crate) disguises: disguise::Disguises,
    gear: gear::ShownGear,
    /// The stance that watchers were last told, by entity.
    stances: BTreeMap<EntityId, Stance>,
    /// The entity ID of each falling block, by world and number.
    falls: BTreeMap<(String, u64), EntityId>,
    /// The entity ID of each minecart, by world and number.
    carts: BTreeMap<(String, u64), EntityId>,
    /// The entity ID of each boat, by world and number.
    boats: BTreeMap<(String, u64), EntityId>,
    /// The boats at the last pass, so that plugins hear which came and went.
    pub(crate) boats_seen: crate::kernel::boat::Seen,
    /// The entity ID of each placed entity, by world and UUID.
    placed: BTreeMap<(String, [u8; 16]), EntityId>,
    pub(crate) npcs: npcs::NpcViews,
    /// What others see the players' bodies do.
    bodies: body::Bodies,
    waypoints: waypoints::Waypoints,
    /// The entity events since the last pass.
    pub(super) statuses: Vec<(String, EntityId, i8)>,
    /// The mounts whose values changed, with their worlds.
    pub(super) builds: Vec<(String, EntityId)>,
}

/// The key of the entity ID `id` among those of the boats or the minecarts.
fn world_of(ids: &BTreeMap<(String, u64), EntityId>, id: EntityId) -> Option<(String, u64)> {
    let found = ids.iter().find(|(_, known)| **known == id);
    found.map(|(key, _)| key.clone())
}

impl Tracking {
    /// The players whose row of the locator bar was handed out to be changed.
    pub(crate) fn take_touched(&mut self, into: &mut std::collections::BTreeSet<EntityId>) {
        self.waypoints.take_touched(into);
    }

    /// Forgets what a stopped plugin changed of what clients see.
    pub(crate) fn drop_plugin(&mut self, plugin: &str) {
        self.tab.drop_plugin(plugin);
        std::sync::Arc::make_mut(&mut self.hidden.rules).drop_plugin(plugin);
        self.outlines.drop_plugin(plugin);
        self.disguises.drop_plugin(plugin);
        self.gear.drop_plugin(plugin);
    }

    /// Forgets the hidden and outlined NPCs and entities of a world that goes.
    pub(crate) fn unload(&mut self, world: &str) {
        std::sync::Arc::make_mut(&mut self.hidden.rules).unload(world);
        self.outlines.unload(world);
    }

    /// What clients know the minecart `number` of `world` as.
    pub(crate) fn cart_id(&self, world: &str, number: u64) -> Option<EntityId> {
        self.carts.get(&(world.to_owned(), number)).copied()
    }

    /// What clients know the boat `number` of `world` as.
    pub(crate) fn boat_id(&self, world: &str, number: u64) -> Option<EntityId> {
        self.boats.get(&(world.to_owned(), number)).copied()
    }

    /// What clients know the block in the air `number` of `world` as.
    pub(crate) fn fall_id(&self, world: &str, number: u64) -> Option<EntityId> {
        self.falls.get(&(world.to_owned(), number)).copied()
    }

    /// The block in the air that clients know as `id`, and its world.
    pub(crate) fn fall_world(&self, id: EntityId) -> Option<(String, u64)> {
        let mut all = self.falls.iter();
        all.find(|&(_, &of)| of == id).map(|(key, _)| key.clone())
    }

    /// The number of the block in the air of `world` that clients know as `target`.
    pub(crate) fn fall_number(&self, world: &str, target: u64) -> Option<u64> {
        let mut of_world = self.falls.iter().filter(|((w, _), _)| w == world);
        of_world
            .find(|(_, id)| id.0 == target)
            .map(|(&(_, number), _)| number)
    }

    /// The number of the boat of `world` that clients know as `target`.
    pub(crate) fn boat_number(&self, world: &str, target: u64) -> Option<u64> {
        let mut of_world = self.boats.iter().filter(|((w, _), _)| w == world);
        of_world
            .find(|(_, id)| id.0 == target)
            .map(|(&(_, number), _)| number)
    }

    /// The world and number of the boat that clients know as `id`.
    pub(crate) fn boat_world(&self, id: EntityId) -> Option<(String, u64)> {
        world_of(&self.boats, id)
    }

    /// The world and UUID of the placed entity that clients know as `id`.
    ///
    /// `ponytail:` a scan of the placed entities that are tracked, for each ridden one in each
    /// tick; keep a reverse map once a profile shows it.
    pub(crate) fn placed_of(&self, id: EntityId) -> Option<(&str, [u8; 16])> {
        let (key, _) = self.placed.iter().find(|(_, known)| **known == id)?;
        Some((&key.0, key.1))
    }

    /// The world and number of the minecart that clients know as `id`.
    pub(crate) fn cart_world(&self, id: EntityId) -> Option<(String, u64)> {
        world_of(&self.carts, id)
    }

    /// The number of the minecart of `world` that clients know as `target`.
    pub(crate) fn cart_number(&self, world: &str, target: u64) -> Option<u64> {
        let mut of_world = self.carts.iter().filter(|((w, _), _)| w == world);
        of_world
            .find(|(_, id)| id.0 == target)
            .map(|(&(_, number), _)| number)
    }
}

impl State {
    /// Tells a player's own client its stance. The client starts and keeps a
    /// glide by itself, so only this ends one.
    pub(crate) fn resend_stance(&mut self, player: EntityId) {
        let stance = self.body(player).stance;
        let uuid = self.players.iter().find(|(_, e)| **e == player);
        if let Some((&uuid, _)) = uuid {
            let change = Tracked::Stance { uuid, stance };
            self.send_command(player, PlayerCommand::Others(vec![change]));
        }
    }

    /// Tells each client what changed about the other players and entities.
    pub(crate) fn track_entities(&mut self) {
        self.update_poses();
        let players = self.tracked_players();
        let scenes = self.scenes(&players);
        // After the scenes, which give new NPCs their entities, and before all that a
        // client is told.
        self.resolve_hidden(&players);
        self.show_disguises(&players);
        let mut outbox = self.tab_list_changes(&players);
        self.update_worn(&players);
        // The viewers are those of the last tick: who sees a miner that has only now come
        // into view hears of its cracks a tick later.
        self.show_cracks(&players, &mut outbox);
        self.tracking.bodies.deaths = self.deaths.take_fallen();
        self.deliver(scenes, &mut outbox);
        self.show_gear_rules(&players, &mut outbox);
        self.tracking.profiles.redrawn();
        self.show_cameras(&mut outbox);
        self.show_waypoints(&players, &mut outbox);
        self.tracking.bodies.swings.clear();
        self.tracking.bodies.asked.clear();
        self.tracking.bodies.hurts.clear();
        for (entity, commands) in outbox.into_commands() {
            self.send_command(entity, PlayerCommand::Others(commands));
        }
        // After the spawns, which the outline of a new entity follows.
        self.show_outlines(&players);
    }
}

impl Tracking {
    /// Shows those who see an entity of `world`, at the next pass, an event of it: it is told
    /// even if the entity goes in the same tick.
    pub(crate) fn status(&mut self, world: String, id: EntityId, event: i8) {
        self.statuses.push((world, id, event));
    }

    /// Tells those who see the mount `id` of `world`, at the next pass, how fast it is now.
    pub(crate) fn attributes(&mut self, world: String, id: EntityId) {
        self.builds.push((world, id));
    }

    /// Tells those who see an entity, at the next pass, this data of it.
    pub(crate) fn redescribe(&mut self, id: EntityId, data: Vec<crate::model::Metadata>) {
        self.bodies.redescribed.push(id, data);
    }

    /// Shows a falling block or TNT anew at the next pass, as its spawn says how it looks.
    pub(crate) fn respawn_fall(&mut self, world: &str, number: u64) {
        self.falls.remove(&(world.to_owned(), number));
    }

    /// Shows the others, at the next pass, that an entity was hurt.
    pub(crate) fn hurt(&mut self, id: EntityId, hurt: crate::model::Hurt) {
        self.bodies.hurts.push((id, hurt));
    }
}
