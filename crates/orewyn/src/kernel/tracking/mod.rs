//! What each client is told about others: once a tick, after the changes of the tick, the tab
//! list, the entities in its view and the locator bar
//! ([ADR 0200](../../../../docs/adr/0200-player-visibility-and-game-modes.md),
//! [ADR 0665](../../../../docs/adr/0665-tracking-in-the-tick.md)).
//!
//! `ponytail:` one command for each watcher, built on the tick thread. Upgrade path: a tracker for
//! each region on the pool, when tracking shows up in tick times.

mod body;
mod camera;
mod deliver;
mod hidden;
mod loose_scene;
mod outline;
mod placed;
mod rules;
mod scene;
mod source;
mod tab_list;
mod tab_overrides;
mod waypoints;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{NpcLook, PlayerCommand, Stance, Tracked};
use uuid::Uuid;

use crate::kernel::entities::Grids;
use crate::kernel::entity_tracking::Tracker;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use scene::Scene;

/// What the kernel keeps about each player's body.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Body {
    pub stance: Stance,
    /// What the last move packet said.
    pub on_ground: bool,
}

/// What tracking keeps between ticks.
#[derive(Debug, Default)]
pub(crate) struct Tracking {
    /// The tracker of each world that has entities.
    trackers: BTreeMap<String, Tracker>,
    pub(crate) tab: tab_list::TabList,
    hidden: hidden::Hidden,
    outlines: outline::Outlines,
    /// The spatial grid of each region.
    grids: Grids,
    /// The stance that watchers were last told, by entity.
    stances: BTreeMap<EntityId, Stance>,
    /// The entity ID of each falling block, by world and number.
    falls: BTreeMap<(String, u64), EntityId>,
    /// The entity ID of each minecart, by world and number.
    carts: BTreeMap<(String, u64), EntityId>,
    /// The entity ID of each placed entity, by world and UUID.
    placed: BTreeMap<(String, [u8; 16]), EntityId>,
    /// The entity ID and look of each NPC. A new look is a new entity.
    npcs: BTreeMap<Uuid, (EntityId, Arc<NpcLook>)>,
    /// What others see the players' bodies do.
    bodies: body::Bodies,
    waypoints: waypoints::Waypoints,
    /// The entity events since the last pass.
    pub(super) statuses: Vec<(String, EntityId, i8)>,
}

impl Tracking {
    /// Forgets what a plugin that stops had changed: the tab list, what it hid and
    /// what it outlined.
    pub(crate) fn drop_plugin(&mut self, plugin: &str) {
        self.tab.drop_plugin(plugin);
        self.hidden.rules.drop_plugin(plugin);
        self.outlines.drop_plugin(plugin);
    }

    /// Forgets the hidden and outlined NPCs and entities of a world that goes.
    pub(crate) fn unload(&mut self, world: &str) {
        self.hidden.rules.unload(world);
        self.outlines.unload(world);
    }

    /// The entity ID that an NPC is shown with.
    pub(crate) fn npc_id(&self, uuid: Uuid) -> Option<EntityId> {
        self.npcs.get(&uuid).map(|(id, _)| *id)
    }

    /// The look of the NPC that is shown as `entity`.
    fn npc_look(&self, entity: EntityId) -> Option<&NpcLook> {
        let mut npcs = self.npcs.values();
        npcs.find(|(id, _)| *id == entity).map(|(_, look)| &**look)
    }

    /// What clients know the minecart `number` of `world` as.
    pub(crate) fn cart_id(&self, world: &str, number: u64) -> Option<EntityId> {
        self.carts.get(&(world.to_owned(), number)).copied()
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
        self.update_swimming();
        let players = self.tracked_players();
        let scenes = self.scenes(&players);
        // After the scenes, which give new NPCs their entities, and before all that a
        // client is told.
        self.resolve_hidden(&players);
        let mut outbox = self.tab_list_changes(&players);
        self.fill_grids(&scenes);
        self.update_worn(&players);
        // The viewers are those of the last tick: who sees a miner that has only now come
        // into view hears of its cracks a tick later.
        self.show_cracks(&players, &mut outbox);
        self.tracking.bodies.deaths = self.deaths.take_fallen();
        self.deliver(scenes, &mut outbox);
        self.show_cameras(&mut outbox);
        self.show_waypoints(&players, &mut outbox);
        self.tracking.bodies.swings.clear();
        self.tracking.bodies.hurts.clear();
        for (entity, commands) in outbox.into_commands() {
            self.send_command(entity, PlayerCommand::Others(commands));
        }
        // After the spawns, which the outline of a new entity follows.
        self.show_outlines(&players);
    }

    /// Files each entity in the grid of its region.
    fn fill_grids(&mut self, scenes: &BTreeMap<String, Scene>) {
        let mut live = BTreeSet::new();
        for (world, scene) in scenes {
            for e in &scene.entities {
                let [x, _, z] = e.position;
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "a block coordinate; saturates"
                )]
                let region = self
                    .parts
                    .region_at(world, x.floor() as i32, z.floor() as i32);
                self.tracking
                    .grids
                    .set(e.id, (world.clone(), region), e.position);
                live.insert(e.id);
            }
        }
        self.tracking.grids.retain(|e| live.contains(&e));
    }
}

impl Tracking {
    /// Shows those who see an entity of `world`, at the next pass, an event of it: it is told
    /// even if the entity goes in the same tick.
    pub(crate) fn status(&mut self, world: String, id: EntityId, event: i8) {
        self.statuses.push((world, id, event));
    }

    /// Shows the others, at the next pass, that an entity was hurt.
    pub(crate) fn hurt(&mut self, id: EntityId, hurt: crate::model::Hurt) {
        self.bodies.hurts.push((id, hurt));
    }
}
